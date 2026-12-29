use super::{
    domain::{Member, MemberChanges, MemberFilter, MemberStatus, NewMember, TransitionOutcome},
    error::MemberError,
    repository,
};
use crate::{
    ActorType, AuditActor, AuditEvent, AuditResult, AuditService, TenantError, TenantService,
    TenantStatus, UserError, UserService, UserStatus,
};
use chrono::Utc;
use iam_database::PgPool;
use iam_http::{PageRequest, Pagination};
use iam_http::{RequestId, SnowflakeGenerator, SnowflakeId, TenantContext};
use serde_json::json;
use std::sync::Arc;

const MAX_PAGE_OFFSET: u64 = 100_000;
const MEMBER_SORT_COLUMNS: &[&str] = &["status", "created_at", "updated_at", "id"];

#[derive(Clone)]
pub struct MemberService {
    pool: PgPool,
    ids: Arc<SnowflakeGenerator>,
    audit: AuditService,
    tenants: TenantService,
    users: UserService,
}

#[derive(Clone, Copy)]
struct OperationActor {
    request_id: RequestId,
    actor_type: ActorType,
    actor_id: SnowflakeId,
    tenant_id: SnowflakeId,
}

impl OperationActor {
    fn platform(tenant_id: SnowflakeId, actor: AuditActor) -> Self {
        Self {
            request_id: actor.request_id,
            actor_type: ActorType::Platform,
            actor_id: actor.actor_id,
            tenant_id,
        }
    }

    fn tenant(context: &TenantContext, request_id: RequestId) -> Self {
        Self {
            request_id,
            actor_type: ActorType::Tenant,
            actor_id: context.identity().user_id(),
            tenant_id: context.tenant_id(),
        }
    }
}

impl MemberService {
    pub fn new(
        pool: PgPool,
        ids: Arc<SnowflakeGenerator>,
        audit: AuditService,
        tenants: TenantService,
        users: UserService,
    ) -> Self {
        Self {
            pool,
            ids,
            audit,
            tenants,
            users,
        }
    }

    pub async fn list_for_platform(
        &self,
        tenant_id: SnowflakeId,
        filter: MemberFilter,
        page: PageRequest,
    ) -> Result<(Vec<Member>, Pagination), MemberError> {
        self.ensure_tenant_exists(tenant_id).await?;
        self.list_scoped(tenant_id, filter, page).await
    }

    pub async fn list_for_tenant(
        &self,
        context: &TenantContext,
        filter: MemberFilter,
        page: PageRequest,
    ) -> Result<(Vec<Member>, Pagination), MemberError> {
        self.list_scoped(context.tenant_id(), filter, page).await
    }

    pub async fn get_for_platform(
        &self,
        tenant_id: SnowflakeId,
        member_id: SnowflakeId,
    ) -> Result<Member, MemberError> {
        self.ensure_tenant_exists(tenant_id).await?;
        self.get_scoped(tenant_id, member_id).await
    }

    pub async fn get_for_tenant(
        &self,
        context: &TenantContext,
        member_id: SnowflakeId,
    ) -> Result<Member, MemberError> {
        self.get_scoped(context.tenant_id(), member_id).await
    }

    pub async fn add_for_platform(
        &self,
        tenant_id: SnowflakeId,
        input: NewMember,
        actor: AuditActor,
    ) -> Result<Member, MemberError> {
        self.add_scoped(tenant_id, input, OperationActor::platform(tenant_id, actor))
            .await
    }

    pub async fn add_for_tenant(
        &self,
        context: &TenantContext,
        input: NewMember,
        request_id: RequestId,
    ) -> Result<Member, MemberError> {
        self.add_scoped(
            context.tenant_id(),
            input,
            OperationActor::tenant(context, request_id),
        )
        .await
    }

    pub async fn update_for_platform(
        &self,
        tenant_id: SnowflakeId,
        member_id: SnowflakeId,
        changes: MemberChanges,
        actor: AuditActor,
    ) -> Result<Member, MemberError> {
        let actor = OperationActor::platform(tenant_id, actor);
        if let Err(error) = self.ensure_tenant_exists(tenant_id).await {
            self.record_failure(
                actor,
                "member.update",
                Some(member_id),
                None,
                changes.status.map(MemberStatus::as_str),
                &error,
            )
            .await;
            return Err(error);
        }
        self.update_scoped(tenant_id, member_id, changes, actor)
            .await
    }

    pub async fn update_for_tenant(
        &self,
        context: &TenantContext,
        member_id: SnowflakeId,
        changes: MemberChanges,
        request_id: RequestId,
    ) -> Result<Member, MemberError> {
        self.update_scoped(
            context.tenant_id(),
            member_id,
            changes,
            OperationActor::tenant(context, request_id),
        )
        .await
    }

    pub async fn restore_for_platform(
        &self,
        tenant_id: SnowflakeId,
        member_id: SnowflakeId,
        actor: AuditActor,
    ) -> Result<Member, MemberError> {
        let actor = OperationActor::platform(tenant_id, actor);
        if let Err(error) = self.ensure_tenant_exists(tenant_id).await {
            self.record_failure(
                actor,
                "member.restore",
                Some(member_id),
                None,
                Some(MemberStatus::Active.as_str()),
                &error,
            )
            .await;
            return Err(error);
        }
        self.restore_scoped(tenant_id, member_id, actor).await
    }

    pub async fn restore_for_tenant(
        &self,
        context: &TenantContext,
        member_id: SnowflakeId,
        request_id: RequestId,
    ) -> Result<Member, MemberError> {
        self.restore_scoped(
            context.tenant_id(),
            member_id,
            OperationActor::tenant(context, request_id),
        )
        .await
    }

    pub async fn resolve_active(
        &self,
        user_id: SnowflakeId,
        tenant_id: SnowflakeId,
    ) -> Result<SnowflakeId, MemberError> {
        let user = self
            .users
            .get(user_id)
            .await
            .map_err(|_| MemberError::TenantAccessDenied)?;
        if user.status != UserStatus::Active {
            return Err(MemberError::TenantAccessDenied);
        }
        self.resolve_active_membership(user_id, tenant_id).await
    }

    pub(crate) async fn resolve_active_membership(
        &self,
        user_id: SnowflakeId,
        tenant_id: SnowflakeId,
    ) -> Result<SnowflakeId, MemberError> {
        self.resolve_active_membership_inner(user_id, tenant_id)
            .await
            .map_err(|_| MemberError::TenantAccessDenied)
    }

    pub(crate) async fn lock_existing_in_tx(
        &self,
        connection: &mut iam_database::PgConnection,
        tenant_id: SnowflakeId,
        member_id: SnowflakeId,
    ) -> Result<Member, MemberError> {
        repository::lock_by_id(connection, tenant_id, member_id)
            .await?
            .ok_or(MemberError::NotFound)
    }

    async fn resolve_active_membership_inner(
        &self,
        user_id: SnowflakeId,
        tenant_id: SnowflakeId,
    ) -> Result<SnowflakeId, ()> {
        let tenant = self.tenants.get(tenant_id).await.map_err(|_| ())?;
        if tenant.status != TenantStatus::Active {
            return Err(());
        }
        let mut connection = self.pool.acquire().await.map_err(|_| ())?;
        repository::find_active_by_user(&mut connection, tenant_id, user_id)
            .await
            .map_err(|_| ())?
            .ok_or(())
    }

    async fn ensure_tenant_exists(&self, tenant_id: SnowflakeId) -> Result<(), MemberError> {
        match self.tenants.get(tenant_id).await {
            Ok(_) => Ok(()),
            Err(TenantError::NotFound) => Err(MemberError::TenantNotFound),
            Err(_) => Err(MemberError::Internal),
        }
    }

    async fn get_scoped(
        &self,
        tenant_id: SnowflakeId,
        member_id: SnowflakeId,
    ) -> Result<Member, MemberError> {
        let mut connection = self.pool.acquire().await.map_err(|error| {
            crate::error::sql_error("member.acquire", error);
            MemberError::Internal
        })?;
        repository::find_by_id(&mut connection, tenant_id, member_id)
            .await?
            .ok_or(MemberError::NotFound)
    }

    async fn list_scoped(
        &self,
        tenant_id: SnowflakeId,
        filter: MemberFilter,
        page: PageRequest,
    ) -> Result<(Vec<Member>, Pagination), MemberError> {
        let offset = page
            .offset(MAX_PAGE_OFFSET)
            .map_err(MemberError::from_pagination)?;
        let sort = page
            .sort_columns(MEMBER_SORT_COLUMNS)
            .map_err(MemberError::from_pagination)?;
        let mut tx = self.pool.begin().await.map_err(|error| {
            crate::error::sql_error("member.begin", error);
            MemberError::Internal
        })?;
        let total = repository::count(&mut tx, tenant_id, filter).await?;
        let members = repository::page(
            &mut tx,
            tenant_id,
            filter,
            &sort,
            i64::from(page.page_size),
            i64::try_from(offset).map_err(|_| {
                crate::error::internal("member.service");
                MemberError::Internal
            })?,
        )
        .await?;
        tx.commit().await.map_err(|error| {
            crate::error::sql_error("member.commit", error);
            MemberError::Internal
        })?;
        Ok((members, page.pagination(total)))
    }

    async fn add_scoped(
        &self,
        tenant_id: SnowflakeId,
        input: NewMember,
        actor: OperationActor,
    ) -> Result<Member, MemberError> {
        let member_id = self.next_id()?;
        let audit_id = self.next_id()?;
        let now = Utc::now();
        let mut tx = self.pool.begin().await.map_err(|error| {
            crate::error::sql_error("member.begin", error);
            MemberError::Internal
        })?;
        if let Err(error) = self.tenants.lock_existing(&mut tx, tenant_id).await {
            let _ = tx.rollback().await;
            let error = map_tenant_lock_error(error);
            self.record_failure(
                actor,
                "member.create",
                None,
                None,
                Some(MemberStatus::Active.as_str()),
                &error,
            )
            .await;
            return Err(error);
        }
        if let Err(error) = self.users.lock_existing(&mut tx, input.user_id).await {
            let _ = tx.rollback().await;
            let error = map_user_lock_error(error);
            self.record_failure(
                actor,
                "member.create",
                None,
                None,
                Some(MemberStatus::Active.as_str()),
                &error,
            )
            .await;
            return Err(error);
        }
        let member = match repository::insert(
            &mut tx,
            member_id,
            tenant_id,
            input.user_id,
            MemberStatus::Active,
            now,
        )
        .await
        {
            Ok(member) => member,
            Err(error) => {
                let _ = tx.rollback().await;
                let error = MemberError::from(error);
                self.record_failure(
                    actor,
                    "member.create",
                    None,
                    None,
                    Some(MemberStatus::Active.as_str()),
                    &error,
                )
                .await;
                return Err(error);
            }
        };
        let event = AuditEvent {
            id: audit_id,
            request_id: actor.request_id,
            tenant_id: Some(actor.tenant_id),
            actor_type: actor.actor_type,
            actor_id: Some(actor.actor_id),
            action: "member.create".into(),
            resource_type: "member".into(),
            resource_id: Some(member.id),
            before_data: None,
            after_data: Some(json!({"status": member.status.as_str()})),
            result: AuditResult::Success,
            failure_reason: None,
            created_at: now,
        };
        if self.audit.record_success(&mut tx, &event).await.is_err() {
            let _ = tx.rollback().await;
            crate::error::internal("member.service");
            let error = MemberError::Internal;
            self.record_failure(
                actor,
                "member.create",
                Some(member.id),
                None,
                Some(member.status.as_str()),
                &error,
            )
            .await;
            return Err(error);
        }
        if let Err(error) = tx.commit().await {
            crate::error::sql_error("member.commit", error);
            crate::error::internal("member.service");
            let error = MemberError::Internal;
            self.record_failure(
                actor,
                "member.create",
                Some(member.id),
                None,
                Some(member.status.as_str()),
                &error,
            )
            .await;
            return Err(error);
        }
        Ok(member)
    }

    async fn update_scoped(
        &self,
        tenant_id: SnowflakeId,
        member_id: SnowflakeId,
        changes: MemberChanges,
        actor: OperationActor,
    ) -> Result<Member, MemberError> {
        let audit_id = self.next_id()?;
        let mut tx = self.pool.begin().await.map_err(|error| {
            crate::error::sql_error("member.begin", error);
            MemberError::Internal
        })?;
        let member = match repository::lock_by_id(&mut tx, tenant_id, member_id).await {
            Ok(Some(member)) => member,
            Ok(None) => {
                let _ = tx.rollback().await;
                let error = MemberError::NotFound;
                self.record_failure(
                    actor,
                    "member.update",
                    Some(member_id),
                    None,
                    changes.status.map(MemberStatus::as_str),
                    &error,
                )
                .await;
                return Err(error);
            }
            Err(error) => {
                let _ = tx.rollback().await;
                let error = MemberError::from(error);
                self.record_failure(
                    actor,
                    "member.update",
                    Some(member_id),
                    None,
                    changes.status.map(MemberStatus::as_str),
                    &error,
                )
                .await;
                return Err(error);
            }
        };
        let before_status = member.status.as_str();
        let Some(target) = changes.status else {
            let _ = tx.rollback().await;
            return Ok(member);
        };
        let next_status = match member.transition(target) {
            Ok(TransitionOutcome::Unchanged) => {
                let _ = tx.rollback().await;
                return Ok(member);
            }
            Ok(TransitionOutcome::Changed(status)) => status,
            Err(_) => {
                let _ = tx.rollback().await;
                let error = MemberError::InvalidTransition;
                self.record_failure(
                    actor,
                    "member.update",
                    Some(member_id),
                    Some(before_status),
                    Some(target.as_str()),
                    &error,
                )
                .await;
                return Err(error);
            }
        };
        let now = Utc::now();
        let updated = match repository::update_status(
            &mut tx,
            tenant_id,
            member_id,
            next_status,
            now,
        )
        .await
        {
            Ok(Some(updated)) => updated,
            Ok(None) => {
                let _ = tx.rollback().await;
                let error = MemberError::NotFound;
                self.record_failure(
                    actor,
                    "member.update",
                    Some(member_id),
                    Some(before_status),
                    Some(next_status.as_str()),
                    &error,
                )
                .await;
                return Err(error);
            }
            Err(error) => {
                let _ = tx.rollback().await;
                let error = MemberError::from(error);
                self.record_failure(
                    actor,
                    "member.update",
                    Some(member_id),
                    Some(before_status),
                    Some(next_status.as_str()),
                    &error,
                )
                .await;
                return Err(error);
            }
        };
        let event = AuditEvent {
            id: audit_id,
            request_id: actor.request_id,
            tenant_id: Some(actor.tenant_id),
            actor_type: actor.actor_type,
            actor_id: Some(actor.actor_id),
            action: "member.update".into(),
            resource_type: "member".into(),
            resource_id: Some(updated.id),
            before_data: Some(json!({"status": before_status})),
            after_data: Some(json!({"status": next_status.as_str()})),
            result: AuditResult::Success,
            failure_reason: None,
            created_at: now,
        };
        if self.audit.record_success(&mut tx, &event).await.is_err() {
            let _ = tx.rollback().await;
            crate::error::internal("member.service");
            let error = MemberError::Internal;
            self.record_failure(
                actor,
                "member.update",
                Some(member_id),
                Some(before_status),
                Some(next_status.as_str()),
                &error,
            )
            .await;
            return Err(error);
        }
        if let Err(error) = tx.commit().await {
            crate::error::sql_error("member.commit", error);
            crate::error::internal("member.service");
            let error = MemberError::Internal;
            self.record_failure(
                actor,
                "member.update",
                Some(member_id),
                Some(before_status),
                Some(next_status.as_str()),
                &error,
            )
            .await;
            return Err(error);
        }
        Ok(updated)
    }

    async fn restore_scoped(
        &self,
        tenant_id: SnowflakeId,
        member_id: SnowflakeId,
        actor: OperationActor,
    ) -> Result<Member, MemberError> {
        let audit_id = self.next_id()?;
        let mut tx = self.pool.begin().await.map_err(|error| {
            crate::error::sql_error("member.begin", error);
            MemberError::Internal
        })?;
        let member = match repository::lock_by_id(&mut tx, tenant_id, member_id).await {
            Ok(Some(member)) => member,
            Ok(None) => {
                let _ = tx.rollback().await;
                let error = MemberError::NotFound;
                self.record_failure(
                    actor,
                    "member.restore",
                    Some(member_id),
                    None,
                    Some(MemberStatus::Active.as_str()),
                    &error,
                )
                .await;
                return Err(error);
            }
            Err(error) => {
                let _ = tx.rollback().await;
                let error = MemberError::from(error);
                self.record_failure(
                    actor,
                    "member.restore",
                    Some(member_id),
                    None,
                    Some(MemberStatus::Active.as_str()),
                    &error,
                )
                .await;
                return Err(error);
            }
        };
        let before_status = member.status.as_str();
        let next_status = match member.restore() {
            Ok(TransitionOutcome::Changed(status)) => status,
            Ok(TransitionOutcome::Unchanged) | Err(_) => {
                let _ = tx.rollback().await;
                let error = MemberError::InvalidTransition;
                self.record_failure(
                    actor,
                    "member.restore",
                    Some(member_id),
                    Some(before_status),
                    Some(MemberStatus::Active.as_str()),
                    &error,
                )
                .await;
                return Err(error);
            }
        };
        let now = Utc::now();
        let updated = match repository::update_status(
            &mut tx,
            tenant_id,
            member_id,
            next_status,
            now,
        )
        .await
        {
            Ok(Some(updated)) => updated,
            Ok(None) => {
                let _ = tx.rollback().await;
                let error = MemberError::NotFound;
                self.record_failure(
                    actor,
                    "member.restore",
                    Some(member_id),
                    Some(before_status),
                    Some(next_status.as_str()),
                    &error,
                )
                .await;
                return Err(error);
            }
            Err(error) => {
                let _ = tx.rollback().await;
                let error = MemberError::from(error);
                self.record_failure(
                    actor,
                    "member.restore",
                    Some(member_id),
                    Some(before_status),
                    Some(next_status.as_str()),
                    &error,
                )
                .await;
                return Err(error);
            }
        };
        let event = AuditEvent {
            id: audit_id,
            request_id: actor.request_id,
            tenant_id: Some(actor.tenant_id),
            actor_type: actor.actor_type,
            actor_id: Some(actor.actor_id),
            action: "member.restore".into(),
            resource_type: "member".into(),
            resource_id: Some(updated.id),
            before_data: Some(json!({"status": before_status})),
            after_data: Some(json!({"status": next_status.as_str()})),
            result: AuditResult::Success,
            failure_reason: None,
            created_at: now,
        };
        if self.audit.record_success(&mut tx, &event).await.is_err() {
            let _ = tx.rollback().await;
            crate::error::internal("member.service");
            let error = MemberError::Internal;
            self.record_failure(
                actor,
                "member.restore",
                Some(member_id),
                Some(before_status),
                Some(next_status.as_str()),
                &error,
            )
            .await;
            return Err(error);
        }
        if let Err(error) = tx.commit().await {
            crate::error::sql_error("member.commit", error);
            crate::error::internal("member.service");
            let error = MemberError::Internal;
            self.record_failure(
                actor,
                "member.restore",
                Some(member_id),
                Some(before_status),
                Some(next_status.as_str()),
                &error,
            )
            .await;
            return Err(error);
        }
        Ok(updated)
    }

    fn next_id(&self) -> Result<SnowflakeId, MemberError> {
        self.ids.next_id().map_err(|_| {
            crate::error::internal("member.service");
            MemberError::Internal
        })
    }

    #[allow(clippy::too_many_arguments)]
    async fn record_failure(
        &self,
        actor: OperationActor,
        action: &'static str,
        resource_id: Option<SnowflakeId>,
        before_status: Option<&'static str>,
        after_status: Option<&'static str>,
        error: &MemberError,
    ) {
        let Ok(id) = self.ids.next_id() else {
            return;
        };
        let event = AuditEvent {
            id,
            request_id: actor.request_id,
            tenant_id: Some(actor.tenant_id),
            actor_type: actor.actor_type,
            actor_id: Some(actor.actor_id),
            action: action.into(),
            resource_type: "member".into(),
            resource_id,
            before_data: before_status.map(|status| json!({"status": status})),
            after_data: after_status.map(|status| json!({"status": status})),
            result: AuditResult::Failure,
            failure_reason: Some(error.failure_reason()),
            created_at: Utc::now(),
        };
        let _ = self.audit.record_failure(&event).await;
    }
}

fn map_tenant_lock_error(error: TenantError) -> MemberError {
    match error {
        TenantError::NotFound => MemberError::TenantNotFound,
        _ => MemberError::Internal,
    }
}

fn map_user_lock_error(error: UserError) -> MemberError {
    match error {
        UserError::NotFound => MemberError::UserNotFound,
        _ => MemberError::Internal,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        NewMember, NewTenant, NewUser, Services, TenantChanges, TenantStatus, UserChanges,
        UserStatus,
    };
    use iam_database::PgPool;
    use iam_http::{RequestId, SnowflakeGenerator};
    use secrecy::SecretString;

    fn actor(ids: &SnowflakeGenerator) -> AuditActor {
        AuditActor {
            request_id: RequestId::now_v7(),
            actor_id: ids.next_id().unwrap(),
        }
    }

    #[sqlx::test(migrator = "iam_database::MIGRATOR")]
    async fn resolve_active_membership_checks_tenant_and_member_status(pool: PgPool) {
        let ids = Arc::new(SnowflakeGenerator::new(34).unwrap());
        let services = Services::new(
            pool,
            ids.clone(),
            SecretString::from("member-resolve-test-secret".to_owned()),
            100,
        );
        let active_tenant = services
            .tenant
            .create(
                NewTenant {
                    code: "resolve-membership".into(),
                    name: "Resolve Membership".into(),
                },
                actor(&ids),
            )
            .await
            .unwrap();
        let disabled_tenant = services
            .tenant
            .create(
                NewTenant {
                    code: "resolve-membership-disabled".into(),
                    name: "Resolve Membership Disabled".into(),
                },
                actor(&ids),
            )
            .await
            .unwrap();
        services
            .tenant
            .update(
                disabled_tenant.id,
                TenantChanges {
                    name: None,
                    status: Some(TenantStatus::Disabled),
                },
                actor(&ids),
            )
            .await
            .unwrap();

        let active_user = services
            .user
            .create(
                NewUser {
                    username: "resolve.membership.active".into(),
                    email: "resolve.membership.active@example.com".into(),
                    display_name: None,
                },
                actor(&ids),
            )
            .await
            .unwrap();
        let disabled_member_user = services
            .user
            .create(
                NewUser {
                    username: "resolve.membership.disabled".into(),
                    email: "resolve.membership.disabled@example.com".into(),
                    display_name: None,
                },
                actor(&ids),
            )
            .await
            .unwrap();
        let removed_member_user = services
            .user
            .create(
                NewUser {
                    username: "resolve.membership.removed".into(),
                    email: "resolve.membership.removed@example.com".into(),
                    display_name: None,
                },
                actor(&ids),
            )
            .await
            .unwrap();
        let missing_member_user = services
            .user
            .create(
                NewUser {
                    username: "resolve.membership.missing".into(),
                    email: "resolve.membership.missing@example.com".into(),
                    display_name: None,
                },
                actor(&ids),
            )
            .await
            .unwrap();

        let active_member = services
            .member
            .add_for_platform(
                active_tenant.id,
                NewMember {
                    user_id: active_user.id,
                },
                actor(&ids),
            )
            .await
            .unwrap();
        services
            .member
            .add_for_platform(
                disabled_tenant.id,
                NewMember {
                    user_id: active_user.id,
                },
                actor(&ids),
            )
            .await
            .unwrap();
        let disabled_member = services
            .member
            .add_for_platform(
                active_tenant.id,
                NewMember {
                    user_id: disabled_member_user.id,
                },
                actor(&ids),
            )
            .await
            .unwrap();
        services
            .member
            .update_for_platform(
                active_tenant.id,
                disabled_member.id,
                MemberChanges {
                    status: Some(MemberStatus::Disabled),
                },
                actor(&ids),
            )
            .await
            .unwrap();
        let removed_member = services
            .member
            .add_for_platform(
                active_tenant.id,
                NewMember {
                    user_id: removed_member_user.id,
                },
                actor(&ids),
            )
            .await
            .unwrap();
        services
            .member
            .update_for_platform(
                active_tenant.id,
                removed_member.id,
                MemberChanges {
                    status: Some(MemberStatus::Removed),
                },
                actor(&ids),
            )
            .await
            .unwrap();

        assert_eq!(
            services
                .member
                .resolve_active_membership(active_user.id, active_tenant.id)
                .await
                .unwrap(),
            active_member.id
        );
        for (user_id, tenant_id) in [
            (active_user.id, disabled_tenant.id),
            (disabled_member_user.id, active_tenant.id),
            (removed_member_user.id, active_tenant.id),
            (missing_member_user.id, active_tenant.id),
        ] {
            let error = services
                .member
                .resolve_active_membership(user_id, tenant_id)
                .await
                .unwrap_err();
            assert!(matches!(error, MemberError::TenantAccessDenied));
        }

        services
            .user
            .update(
                active_user.id,
                UserChanges {
                    status: Some(UserStatus::Disabled),
                    ..Default::default()
                },
                actor(&ids),
            )
            .await
            .unwrap();
        assert_eq!(
            services
                .member
                .resolve_active_membership(active_user.id, active_tenant.id)
                .await
                .unwrap(),
            active_member.id
        );
        assert!(matches!(
            services
                .member
                .resolve_active(active_user.id, active_tenant.id)
                .await,
            Err(MemberError::TenantAccessDenied)
        ));
    }
}
