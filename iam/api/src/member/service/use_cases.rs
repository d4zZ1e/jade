use crate::audit::OperationActor;
use crate::member::domain::Member;
use crate::member::infrastructure::tx as member_tx;
use crate::{
    AuditActor, AuditEvent, AuditResult, AuditService, MemberChanges, MemberError, MemberStatus,
    NewMember, TenantError, UserError,
};
use chrono::Utc;
use iam_database::PgPool;
use iam_http::{PageRequest, Pagination};
use iam_http::{RequestId, SnowflakeGenerator, SnowflakeId, TenantContext};
use serde_json::json;
use std::sync::Arc;

#[derive(Clone)]
pub struct MemberUseCases {
    pool: PgPool,
    ids: Arc<SnowflakeGenerator>,
    audit: AuditService,
    members: crate::MemberService,
}

impl MemberUseCases {
    pub fn new(pool: PgPool, ids: Arc<SnowflakeGenerator>, audit: AuditService) -> Self {
        let members = crate::MemberService::new(pool.clone());
        Self {
            pool,
            ids,
            audit,
            members,
        }
    }

    /// Trusted tenant-scoped read for tests and local bootstrap fixtures.
    /// No HTTP route reaches this helper and no platform permission implies it.
    pub async fn list_trusted(
        &self,
        tenant_id: SnowflakeId,
        filter: crate::MemberFilter,
        page: PageRequest,
    ) -> Result<(Vec<Member>, Pagination), MemberError> {
        self.members.list_trusted(tenant_id, filter, page).await
    }

    pub async fn list_for_tenant(
        &self,
        context: &TenantContext,
        filter: crate::MemberFilter,
        page: PageRequest,
    ) -> Result<(Vec<Member>, Pagination), MemberError> {
        self.members.list_for_tenant(context, filter, page).await
    }

    pub async fn get_trusted(
        &self,
        tenant_id: SnowflakeId,
        member_id: SnowflakeId,
    ) -> Result<Member, MemberError> {
        self.members.get_trusted(tenant_id, member_id).await
    }

    pub async fn get_for_tenant(
        &self,
        context: &TenantContext,
        member_id: SnowflakeId,
    ) -> Result<Member, MemberError> {
        self.members.get_for_tenant(context, member_id).await
    }

    pub async fn resolve_active(
        &self,
        user_id: SnowflakeId,
        tenant_id: SnowflakeId,
    ) -> Result<SnowflakeId, MemberError> {
        self.members.resolve_active(user_id, tenant_id).await
    }

    /// Trusted fixture write path; tenant membership is otherwise managed only
    /// through the tenant domain entry or the local `seed` bootstrap.
    pub async fn add_trusted(
        &self,
        tenant_id: SnowflakeId,
        input: NewMember,
        actor: AuditActor,
    ) -> Result<Member, MemberError> {
        self.add_scoped(
            tenant_id,
            input,
            OperationActor::trusted_for_tenant(tenant_id, actor),
        )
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

    /// Trusted fixture write path; tenant membership is otherwise managed only
    /// through the tenant domain entry or the local `seed` bootstrap.
    pub async fn update_trusted(
        &self,
        tenant_id: SnowflakeId,
        member_id: SnowflakeId,
        changes: MemberChanges,
        actor: AuditActor,
    ) -> Result<Member, MemberError> {
        let actor = OperationActor::trusted_for_tenant(tenant_id, actor);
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

    /// Trusted fixture write path; tenant membership is otherwise managed only
    /// through the tenant domain entry or the local `seed` bootstrap.
    pub async fn restore_trusted(
        &self,
        tenant_id: SnowflakeId,
        member_id: SnowflakeId,
        actor: AuditActor,
    ) -> Result<Member, MemberError> {
        let actor = OperationActor::trusted_for_tenant(tenant_id, actor);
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
        if let Err(error) = crate::tenant::tx::lock_existing(&mut tx, tenant_id).await {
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
        if let Err(error) = crate::user::tx::lock_existing(&mut tx, input.user_id).await {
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
        let member =
            match member_tx::insert_active(&mut tx, member_id, tenant_id, input.user_id, now).await
            {
                Ok(member) => member,
                Err(error) => {
                    let _ = tx.rollback().await;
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
            tenant_id: actor.tenant_id,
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
        let member = match member_tx::lock_existing(&mut tx, tenant_id, member_id).await {
            Ok(member) => member,
            Err(error) => {
                let _ = tx.rollback().await;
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
        let now = Utc::now();
        let updated = match member_tx::change_status(&mut tx, member, target, now).await {
            Ok(member_tx::StatusUpdate::Unchanged(member)) => {
                let _ = tx.rollback().await;
                return Ok(member);
            }
            Ok(member_tx::StatusUpdate::Changed(updated)) => updated,
            Err(error) => {
                let _ = tx.rollback().await;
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
        let event = AuditEvent {
            id: audit_id,
            request_id: actor.request_id,
            tenant_id: actor.tenant_id,
            actor_type: actor.actor_type,
            actor_id: Some(actor.actor_id),
            action: "member.update".into(),
            resource_type: "member".into(),
            resource_id: Some(updated.id),
            before_data: Some(json!({"status": before_status})),
            after_data: Some(json!({"status": updated.status.as_str()})),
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
                Some(target.as_str()),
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
                Some(target.as_str()),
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
        let member = match member_tx::lock_existing(&mut tx, tenant_id, member_id).await {
            Ok(member) => member,
            Err(error) => {
                let _ = tx.rollback().await;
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
        let now = Utc::now();
        let updated = match member_tx::restore(&mut tx, member, now).await {
            Ok(member_tx::StatusUpdate::Changed(updated)) => updated,
            Ok(member_tx::StatusUpdate::Unchanged(_)) | Err(_) => {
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
        let event = AuditEvent {
            id: audit_id,
            request_id: actor.request_id,
            tenant_id: actor.tenant_id,
            actor_type: actor.actor_type,
            actor_id: Some(actor.actor_id),
            action: "member.restore".into(),
            resource_type: "member".into(),
            resource_id: Some(updated.id),
            before_data: Some(json!({"status": before_status})),
            after_data: Some(json!({"status": updated.status.as_str()})),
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
                Some(MemberStatus::Active.as_str()),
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
                Some(MemberStatus::Active.as_str()),
                &error,
            )
            .await;
            return Err(error);
        }
        Ok(updated)
    }

    async fn ensure_tenant_exists(&self, tenant_id: SnowflakeId) -> Result<(), MemberError> {
        let mut connection = self.pool.acquire().await.map_err(|error| {
            crate::error::sql_error("member.acquire", error);
            MemberError::Internal
        })?;
        match crate::tenant::tx::exists(&mut connection, tenant_id).await {
            Ok(true) => Ok(()),
            Ok(false) | Err(TenantError::NotFound) => Err(MemberError::TenantNotFound),
            Err(_) => Err(MemberError::Internal),
        }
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
            tenant_id: actor.tenant_id,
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
            .member_commands
            .add_trusted(
                active_tenant.id,
                NewMember {
                    user_id: active_user.id,
                },
                actor(&ids),
            )
            .await
            .unwrap();
        services
            .member_commands
            .add_trusted(
                disabled_tenant.id,
                NewMember {
                    user_id: active_user.id,
                },
                actor(&ids),
            )
            .await
            .unwrap();
        let disabled_member = services
            .member_commands
            .add_trusted(
                active_tenant.id,
                NewMember {
                    user_id: disabled_member_user.id,
                },
                actor(&ids),
            )
            .await
            .unwrap();
        services
            .member_commands
            .update_trusted(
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
            .member_commands
            .add_trusted(
                active_tenant.id,
                NewMember {
                    user_id: removed_member_user.id,
                },
                actor(&ids),
            )
            .await
            .unwrap();
        services
            .member_commands
            .update_trusted(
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
