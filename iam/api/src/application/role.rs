use super::OperationActor;
use crate::role::{
    domain::{
        NewRole, Role, RoleChanges, RoleFilter, RoleStatus, ValidationIssue, role_domain,
        tenant_domain,
    },
    error::RoleError,
    system::{self, SystemRoleTemplate},
    tx as repository,
};
use crate::{
    ActorType, AuditEvent, AuditResult, AuditService, MemberError, MemberStatus, Permission,
    ResourceError, ResourceScope, TenantError, TenantStatus, UserError, UserStatus,
};
use chrono::{DateTime, Utc};
use iam_database::{PgConnection, PgPool};
use iam_http::{PageRequest, Pagination};
use iam_http::{RequestId, SnowflakeGenerator, SnowflakeId, TenantContext};
use serde_json::json;
use std::sync::Arc;

const ROLE_SYNC_LOCK: i64 = 0x524f_4c45_5359_4e01;
const SYSTEM_GRANTOR_ID: i64 = 1;
const MAX_PAGE_OFFSET: u64 = 100_000;
const ROLE_SORT_COLUMNS: &[&str] = &[
    "code",
    "name",
    "status",
    "is_system",
    "created_at",
    "updated_at",
    "id",
];

#[derive(Clone)]
pub struct RoleService {
    pool: PgPool,
    ids: Arc<SnowflakeGenerator>,
    audit: AuditService,
}

impl RoleService {
    pub fn new(pool: PgPool, ids: Arc<SnowflakeGenerator>, audit: AuditService) -> Self {
        Self { pool, ids, audit }
    }

    pub async fn create_platform(
        &self,
        input: NewRole,
        actor: crate::AuditActor,
    ) -> Result<Role, RoleError> {
        self.create_scoped(input, OperationActor::platform(actor))
            .await
    }

    pub async fn create_for_tenant(
        &self,
        context: &TenantContext,
        input: NewRole,
        request_id: RequestId,
    ) -> Result<Role, RoleError> {
        self.create_scoped(input, OperationActor::tenant(context, request_id))
            .await
    }

    pub async fn get_platform(&self, id: SnowflakeId) -> Result<Role, RoleError> {
        self.get_scoped(None, id).await
    }

    pub async fn get_for_tenant(
        &self,
        context: &TenantContext,
        id: SnowflakeId,
    ) -> Result<Role, RoleError> {
        self.get_scoped(Some(context.tenant_id()), id).await
    }

    pub async fn list_platform(
        &self,
        filter: RoleFilter,
        page: PageRequest,
    ) -> Result<(Vec<Role>, Pagination), RoleError> {
        self.list_scoped(None, filter, page).await
    }

    pub async fn list_for_tenant(
        &self,
        context: &TenantContext,
        filter: RoleFilter,
        page: PageRequest,
    ) -> Result<(Vec<Role>, Pagination), RoleError> {
        self.list_scoped(Some(context.tenant_id()), filter, page)
            .await
    }

    pub async fn update_platform(
        &self,
        id: SnowflakeId,
        changes: RoleChanges,
        actor: crate::AuditActor,
    ) -> Result<Role, RoleError> {
        self.update_scoped(id, changes, OperationActor::platform(actor))
            .await
    }

    pub async fn update_for_tenant(
        &self,
        context: &TenantContext,
        id: SnowflakeId,
        changes: RoleChanges,
        request_id: RequestId,
    ) -> Result<Role, RoleError> {
        self.update_scoped(id, changes, OperationActor::tenant(context, request_id))
            .await
    }

    pub async fn delete_platform(
        &self,
        id: SnowflakeId,
        version: i64,
        actor: crate::AuditActor,
    ) -> Result<(), RoleError> {
        self.delete_scoped(id, version, OperationActor::platform(actor))
            .await
    }

    pub async fn delete_for_tenant(
        &self,
        context: &TenantContext,
        id: SnowflakeId,
        version: i64,
        request_id: RequestId,
    ) -> Result<(), RoleError> {
        self.delete_scoped(id, version, OperationActor::tenant(context, request_id))
            .await
    }

    async fn create_scoped(
        &self,
        input: NewRole,
        actor: OperationActor,
    ) -> Result<Role, RoleError> {
        let input = match input.normalized() {
            Ok(input) => input,
            Err(issue) => {
                let error = RoleError::from(issue);
                self.record_failure(
                    actor,
                    "role.create",
                    None,
                    None,
                    Some(RoleStatus::Active.as_str()),
                    &error,
                )
                .await;
                return Err(error);
            }
        };
        let role_id = self.next_id()?;
        let audit_id = self.next_id()?;
        let domain = role_domain(actor.tenant_id);
        let now = Utc::now();
        let mut tx = self.pool.begin().await.map_err(|error| {
            crate::error::sql_error("role.begin", error);
            RoleError::Internal
        })?;
        let role = match repository::insert(
            &mut tx,
            role_id,
            actor.tenant_id,
            &domain,
            &input.code,
            &input.name,
            input.description.as_deref(),
            false,
            1,
            now,
        )
        .await
        {
            Ok(role) => role,
            Err(error) => {
                let _ = tx.rollback().await;
                self.record_failure(
                    actor,
                    "role.create",
                    None,
                    None,
                    Some(RoleStatus::Active.as_str()),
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
            action: "role.create".into(),
            resource_type: "role".into(),
            resource_id: Some(role.id),
            before_data: None,
            after_data: Some(role_audit_snapshot(&role)),
            result: AuditResult::Success,
            failure_reason: None,
            created_at: now,
        };
        if self.audit.record_success(&mut tx, &event).await.is_err() {
            let _ = tx.rollback().await;
            crate::error::internal("role.service");
            let error = RoleError::Internal;
            self.record_failure(
                actor,
                "role.create",
                Some(role.id),
                None,
                Some(role.status.as_str()),
                &error,
            )
            .await;
            return Err(error);
        }
        if let Err(error) = tx.commit().await {
            crate::error::sql_error("role.commit", error);
            crate::error::internal("role.service");
            let error = RoleError::Internal;
            self.record_failure(
                actor,
                "role.create",
                Some(role.id),
                None,
                Some(role.status.as_str()),
                &error,
            )
            .await;
            return Err(error);
        }
        Ok(role)
    }

    async fn get_scoped(
        &self,
        tenant_id: Option<SnowflakeId>,
        id: SnowflakeId,
    ) -> Result<Role, RoleError> {
        let domain = role_domain(tenant_id);
        let mut connection = self.pool.acquire().await.map_err(|error| {
            crate::error::sql_error("role.acquire", error);
            RoleError::Internal
        })?;
        repository::find_by_id(&mut connection, &domain, id)
            .await?
            .ok_or(RoleError::NotFound)
    }

    async fn list_scoped(
        &self,
        tenant_id: Option<SnowflakeId>,
        filter: RoleFilter,
        page: PageRequest,
    ) -> Result<(Vec<Role>, Pagination), RoleError> {
        let offset = page
            .offset(MAX_PAGE_OFFSET)
            .map_err(RoleError::from_pagination)?;
        let sort = page
            .sort_columns(ROLE_SORT_COLUMNS)
            .map_err(RoleError::from_pagination)?;
        let domain = role_domain(tenant_id);
        let mut tx = self.pool.begin().await.map_err(|error| {
            crate::error::sql_error("role.begin", error);
            RoleError::Internal
        })?;
        let total = repository::count(&mut tx, &domain, &filter).await?;
        let roles = repository::page(
            &mut tx,
            &domain,
            &filter,
            &sort,
            i64::from(page.page_size),
            i64::try_from(offset).map_err(|_| {
                crate::error::internal("role.service");
                RoleError::Internal
            })?,
        )
        .await?;
        tx.commit().await.map_err(|error| {
            crate::error::sql_error("role.commit", error);
            RoleError::Internal
        })?;
        Ok((roles, page.pagination(total)))
    }

    async fn update_scoped(
        &self,
        id: SnowflakeId,
        changes: RoleChanges,
        actor: OperationActor,
    ) -> Result<Role, RoleError> {
        let requested_status = changes.status.map(RoleStatus::as_str);
        let changes = match changes.normalized() {
            Ok(changes) => changes,
            Err(issue) => {
                let error = RoleError::from(issue);
                self.record_failure(
                    actor,
                    "role.update",
                    Some(id),
                    None,
                    requested_status,
                    &error,
                )
                .await;
                return Err(error);
            }
        };
        let audit_id = self.next_id()?;
        let domain = role_domain(actor.tenant_id);
        let now = Utc::now();
        let mut tx = self.pool.begin().await.map_err(|error| {
            crate::error::sql_error("role.begin", error);
            RoleError::Internal
        })?;
        let before = match repository::lock_by_id(&mut tx, &domain, id).await {
            Ok(Some(role)) => role,
            Ok(None) => {
                let _ = tx.rollback().await;
                let error = RoleError::NotFound;
                self.record_failure(
                    actor,
                    "role.update",
                    Some(id),
                    None,
                    requested_status,
                    &error,
                )
                .await;
                return Err(error);
            }
            Err(error) => {
                let _ = tx.rollback().await;
                self.record_failure(
                    actor,
                    "role.update",
                    Some(id),
                    None,
                    requested_status,
                    &error,
                )
                .await;
                return Err(error);
            }
        };
        if before.is_system {
            let _ = tx.rollback().await;
            let error = RoleError::SystemProtected;
            self.record_failure(
                actor,
                "role.update",
                Some(id),
                Some(&before),
                requested_status,
                &error,
            )
            .await;
            return Err(error);
        }
        if changes.version != before.version {
            let _ = tx.rollback().await;
            let error = RoleError::VersionConflict;
            self.record_failure(
                actor,
                "role.update",
                Some(id),
                Some(&before),
                requested_status,
                &error,
            )
            .await;
            return Err(error);
        }
        let mut candidate = before.clone();
        candidate.apply_changes(&changes);
        let updated = match repository::update(
            &mut tx,
            &domain,
            id,
            changes.version,
            &candidate.name,
            candidate.description.as_deref(),
            candidate.status,
            now,
        )
        .await
        {
            Ok(Some(updated)) => updated,
            Ok(None) => {
                let _ = tx.rollback().await;
                let error = RoleError::VersionConflict;
                self.record_failure(
                    actor,
                    "role.update",
                    Some(id),
                    Some(&before),
                    requested_status,
                    &error,
                )
                .await;
                return Err(error);
            }
            Err(error) => {
                let _ = tx.rollback().await;
                self.record_failure(
                    actor,
                    "role.update",
                    Some(id),
                    Some(&before),
                    requested_status,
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
            action: "role.update".into(),
            resource_type: "role".into(),
            resource_id: Some(updated.id),
            before_data: Some(role_audit_snapshot(&before)),
            after_data: Some(role_audit_snapshot(&updated)),
            result: AuditResult::Success,
            failure_reason: None,
            created_at: now,
        };
        if self.audit.record_success(&mut tx, &event).await.is_err() {
            let _ = tx.rollback().await;
            crate::error::internal("role.service");
            let error = RoleError::Internal;
            self.record_failure(
                actor,
                "role.update",
                Some(id),
                Some(&before),
                Some(updated.status.as_str()),
                &error,
            )
            .await;
            return Err(error);
        }
        if let Err(error) = tx.commit().await {
            crate::error::sql_error("role.commit", error);
            crate::error::internal("role.service");
            let error = RoleError::Internal;
            self.record_failure(
                actor,
                "role.update",
                Some(id),
                Some(&before),
                Some(updated.status.as_str()),
                &error,
            )
            .await;
            return Err(error);
        }
        Ok(updated)
    }

    async fn delete_scoped(
        &self,
        id: SnowflakeId,
        version: i64,
        actor: OperationActor,
    ) -> Result<(), RoleError> {
        if version <= 0 {
            let error = RoleError::Validation(vec![ValidationIssue::new(
                "version",
                "INVALID_VERSION",
                "Version must be a positive integer",
            )]);
            self.record_failure(actor, "role.delete", Some(id), None, None, &error)
                .await;
            return Err(error);
        }
        let audit_id = self.next_id()?;
        let domain = role_domain(actor.tenant_id);
        let now = Utc::now();
        let mut tx = self.pool.begin().await.map_err(|error| {
            crate::error::sql_error("role.begin", error);
            RoleError::Internal
        })?;
        let role = match repository::lock_by_id(&mut tx, &domain, id).await {
            Ok(Some(role)) => role,
            Ok(None) => {
                let _ = tx.rollback().await;
                let error = RoleError::NotFound;
                self.record_failure(actor, "role.delete", Some(id), None, None, &error)
                    .await;
                return Err(error);
            }
            Err(error) => {
                let _ = tx.rollback().await;
                self.record_failure(actor, "role.delete", Some(id), None, None, &error)
                    .await;
                return Err(error);
            }
        };
        if role.is_system {
            let _ = tx.rollback().await;
            let error = RoleError::SystemProtected;
            self.record_failure(actor, "role.delete", Some(id), Some(&role), None, &error)
                .await;
            return Err(error);
        }
        if version != role.version {
            let _ = tx.rollback().await;
            let error = RoleError::VersionConflict;
            self.record_failure(actor, "role.delete", Some(id), Some(&role), None, &error)
                .await;
            return Err(error);
        }
        match repository::count_assignments_for_role(&mut tx, &domain, id).await {
            Ok(0) => {}
            Ok(_) => {
                let _ = tx.rollback().await;
                let error = RoleError::InUse;
                self.record_failure(actor, "role.delete", Some(id), Some(&role), None, &error)
                    .await;
                return Err(error);
            }
            Err(error) => {
                let _ = tx.rollback().await;
                self.record_failure(actor, "role.delete", Some(id), Some(&role), None, &error)
                    .await;
                return Err(error);
            }
        }
        if let Err(error) = repository::delete_role_permissions_for_role(&mut tx, &domain, id).await
        {
            let _ = tx.rollback().await;
            self.record_failure(actor, "role.delete", Some(id), Some(&role), None, &error)
                .await;
            return Err(error);
        }
        match repository::delete(&mut tx, &domain, id, version).await {
            Ok(true) => {}
            Ok(false) => {
                let _ = tx.rollback().await;
                let error = RoleError::VersionConflict;
                self.record_failure(actor, "role.delete", Some(id), Some(&role), None, &error)
                    .await;
                return Err(error);
            }
            Err(error) => {
                let _ = tx.rollback().await;
                self.record_failure(actor, "role.delete", Some(id), Some(&role), None, &error)
                    .await;
                return Err(error);
            }
        }
        let event = AuditEvent {
            id: audit_id,
            request_id: actor.request_id,
            tenant_id: actor.tenant_id,
            actor_type: actor.actor_type,
            actor_id: Some(actor.actor_id),
            action: "role.delete".into(),
            resource_type: "role".into(),
            resource_id: Some(role.id),
            before_data: Some(role_audit_snapshot(&role)),
            after_data: None,
            result: AuditResult::Success,
            failure_reason: None,
            created_at: now,
        };
        if self.audit.record_success(&mut tx, &event).await.is_err() {
            let _ = tx.rollback().await;
            crate::error::internal("role.service");
            let error = RoleError::Internal;
            self.record_failure(actor, "role.delete", Some(id), Some(&role), None, &error)
                .await;
            return Err(error);
        }
        if let Err(error) = tx.commit().await {
            crate::error::sql_error("role.commit", error);
            crate::error::internal("role.service");
            let error = RoleError::Internal;
            self.record_failure(actor, "role.delete", Some(id), Some(&role), None, &error)
                .await;
            return Err(error);
        }
        Ok(())
    }

    pub async fn list_role_permissions_for_platform(
        &self,
        role_id: SnowflakeId,
    ) -> Result<Vec<Permission>, RoleError> {
        self.list_role_permissions_scoped(None, role_id).await
    }

    pub async fn list_role_permissions_for_tenant(
        &self,
        context: &TenantContext,
        role_id: SnowflakeId,
    ) -> Result<Vec<Permission>, RoleError> {
        self.list_role_permissions_scoped(Some(context.tenant_id()), role_id)
            .await
    }

    async fn list_role_permissions_scoped(
        &self,
        tenant_id: Option<SnowflakeId>,
        role_id: SnowflakeId,
    ) -> Result<Vec<Permission>, RoleError> {
        let domain = role_domain(tenant_id);
        let scope = scope_for_tenant(tenant_id);
        let mut tx = self.pool.begin().await.map_err(|error| {
            crate::error::sql_error("role.begin", error);
            RoleError::Internal
        })?;
        if repository::find_by_id(&mut tx, &domain, role_id)
            .await?
            .is_none()
        {
            let _ = tx.rollback().await;
            return Err(RoleError::NotFound);
        }
        let permissions =
            repository::list_role_permissions(&mut tx, &domain, role_id, scope).await?;
        tx.commit().await.map_err(|error| {
            crate::error::sql_error("role.commit", error);
            RoleError::Internal
        })?;
        Ok(permissions)
    }

    pub async fn grant_permission_for_platform(
        &self,
        role_id: SnowflakeId,
        permission_code: &str,
        actor: crate::AuditActor,
    ) -> Result<Permission, RoleError> {
        self.grant_permissions_for_platform(role_id, &[permission_code.to_owned()], actor)
            .await?
            .pop()
            .ok_or(RoleError::Internal)
    }

    pub async fn grant_permissions_for_platform(
        &self,
        role_id: SnowflakeId,
        permission_codes: &[String],
        actor: crate::AuditActor,
    ) -> Result<Vec<Permission>, RoleError> {
        self.grant_permissions_scoped(role_id, permission_codes, OperationActor::platform(actor))
            .await
    }

    pub async fn grant_permission_for_tenant(
        &self,
        context: &TenantContext,
        role_id: SnowflakeId,
        permission_code: &str,
        request_id: RequestId,
    ) -> Result<Permission, RoleError> {
        self.grant_permissions_for_tenant(
            context,
            role_id,
            &[permission_code.to_owned()],
            request_id,
        )
        .await?
        .pop()
        .ok_or(RoleError::Internal)
    }

    pub async fn grant_permissions_for_tenant(
        &self,
        context: &TenantContext,
        role_id: SnowflakeId,
        permission_codes: &[String],
        request_id: RequestId,
    ) -> Result<Vec<Permission>, RoleError> {
        self.grant_permissions_scoped(
            role_id,
            permission_codes,
            OperationActor::tenant(context, request_id),
        )
        .await
    }

    async fn grant_permissions_scoped(
        &self,
        role_id: SnowflakeId,
        permission_codes: &[String],
        actor: OperationActor,
    ) -> Result<Vec<Permission>, RoleError> {
        let mut unique_codes = Vec::with_capacity(permission_codes.len());
        for code in permission_codes {
            let code = code.as_str();
            if !unique_codes.contains(&code) {
                unique_codes.push(code);
            }
        }
        if unique_codes.is_empty() {
            let error = RoleError::Validation(vec![ValidationIssue::new(
                "permission_codes",
                "EMPTY_PERMISSION_LIST",
                "At least one permission code is required",
            )]);
            self.record_failure(
                actor,
                "role.permission.grant",
                Some(role_id),
                None,
                None,
                &error,
            )
            .await;
            return Err(error);
        }
        let mut relation_ids = Vec::with_capacity(unique_codes.len());
        let mut audit_ids = Vec::with_capacity(unique_codes.len());
        for _ in &unique_codes {
            relation_ids.push(self.next_id()?);
            audit_ids.push(self.next_id()?);
        }
        let domain = role_domain(actor.tenant_id);
        let now = Utc::now();
        let mut tx = self.pool.begin().await.map_err(|error| {
            crate::error::sql_error("role.begin", error);
            RoleError::Internal
        })?;
        let role = match repository::lock_by_id(&mut tx, &domain, role_id).await {
            Ok(Some(role)) => role,
            Ok(None) => {
                let _ = tx.rollback().await;
                let error = RoleError::NotFound;
                self.record_failure(
                    actor,
                    "role.permission.grant",
                    Some(role_id),
                    None,
                    None,
                    &error,
                )
                .await;
                return Err(error);
            }
            Err(error) => {
                let _ = tx.rollback().await;
                self.record_failure(
                    actor,
                    "role.permission.grant",
                    Some(role_id),
                    None,
                    None,
                    &error,
                )
                .await;
                return Err(error);
            }
        };
        if role.is_system {
            let _ = tx.rollback().await;
            let error = RoleError::SystemProtected;
            self.record_failure(
                actor,
                "role.permission.grant",
                Some(role.id),
                Some(&role),
                None,
                &error,
            )
            .await;
            return Err(error);
        }
        let found_permissions =
            match crate::resource::tx::find_active_permissions_by_codes(&mut tx, &unique_codes)
                .await
            {
                Ok(permissions) => permissions,
                Err(error) => {
                    let _ = tx.rollback().await;
                    let error = map_catalog_error(error);
                    self.record_failure(
                        actor,
                        "role.permission.grant",
                        Some(role.id),
                        Some(&role),
                        None,
                        &error,
                    )
                    .await;
                    return Err(error);
                }
            };
        let mut permissions_by_code = found_permissions
            .into_iter()
            .map(|permission| (permission.code.clone(), permission))
            .collect::<std::collections::HashMap<_, _>>();
        let mut permissions = Vec::with_capacity(unique_codes.len());
        for code in &unique_codes {
            let Some(permission) = permissions_by_code.remove(*code) else {
                let _ = tx.rollback().await;
                let error = RoleError::PermissionNotFound;
                self.record_failure(
                    actor,
                    "role.permission.grant",
                    Some(role.id),
                    Some(&role),
                    None,
                    &error,
                )
                .await;
                return Err(error);
            };
            if !permission.scope.matches_role_tenant(actor.tenant_id) {
                let _ = tx.rollback().await;
                let error = RoleError::PermissionNotAssignable;
                self.record_failure(
                    actor,
                    "role.permission.grant",
                    Some(role.id),
                    Some(&role),
                    None,
                    &error,
                )
                .await;
                return Err(error);
            }
            permissions.push(permission);
        }
        for ((permission, relation_id), audit_id) in
            permissions.iter().zip(relation_ids).zip(audit_ids)
        {
            let inserted = match repository::insert_role_permission(
                &mut tx,
                relation_id,
                actor.tenant_id,
                &domain,
                role.id,
                permission.id,
                actor.actor_id,
                now,
            )
            .await
            {
                Ok(inserted) => inserted,
                Err(error) => {
                    let _ = tx.rollback().await;
                    self.record_failure(
                        actor,
                        "role.permission.grant",
                        Some(role.id),
                        Some(&role),
                        None,
                        &error,
                    )
                    .await;
                    return Err(error);
                }
            };
            if inserted {
                let event = AuditEvent {
                    id: audit_id,
                    request_id: actor.request_id,
                    tenant_id: actor.tenant_id,
                    actor_type: actor.actor_type,
                    actor_id: Some(actor.actor_id),
                    action: "role.permission.grant".into(),
                    resource_type: "role".into(),
                    resource_id: Some(role.id),
                    before_data: None,
                    after_data: Some(role_permission_audit_snapshot(&role, permission)),
                    result: AuditResult::Success,
                    failure_reason: None,
                    created_at: now,
                };
                if self.audit.record_success(&mut tx, &event).await.is_err() {
                    let _ = tx.rollback().await;
                    crate::error::internal("role.service");
                    let error = RoleError::Internal;
                    self.record_failure(
                        actor,
                        "role.permission.grant",
                        Some(role.id),
                        Some(&role),
                        None,
                        &error,
                    )
                    .await;
                    return Err(error);
                }
            }
        }
        if let Err(error) = tx.commit().await {
            crate::error::sql_error("role.commit", error);
            crate::error::internal("role.service");
            let error = RoleError::Internal;
            self.record_failure(
                actor,
                "role.permission.grant",
                Some(role.id),
                Some(&role),
                None,
                &error,
            )
            .await;
            return Err(error);
        }
        Ok(permissions)
    }

    pub async fn revoke_permission_for_platform(
        &self,
        role_id: SnowflakeId,
        permission_id: SnowflakeId,
        actor: crate::AuditActor,
    ) -> Result<(), RoleError> {
        self.revoke_permission_scoped(role_id, permission_id, OperationActor::platform(actor))
            .await
    }

    pub async fn revoke_permission_for_tenant(
        &self,
        context: &TenantContext,
        role_id: SnowflakeId,
        permission_id: SnowflakeId,
        request_id: RequestId,
    ) -> Result<(), RoleError> {
        self.revoke_permission_scoped(
            role_id,
            permission_id,
            OperationActor::tenant(context, request_id),
        )
        .await
    }

    async fn revoke_permission_scoped(
        &self,
        role_id: SnowflakeId,
        permission_id: SnowflakeId,
        actor: OperationActor,
    ) -> Result<(), RoleError> {
        let audit_id = self.next_id()?;
        let domain = role_domain(actor.tenant_id);
        let now = Utc::now();
        let mut tx = self.pool.begin().await.map_err(|error| {
            crate::error::sql_error("role.begin", error);
            RoleError::Internal
        })?;
        let role = match repository::lock_by_id(&mut tx, &domain, role_id).await {
            Ok(Some(role)) => role,
            Ok(None) => {
                let _ = tx.rollback().await;
                let error = RoleError::NotFound;
                self.record_failure(
                    actor,
                    "role.permission.revoke",
                    Some(role_id),
                    None,
                    None,
                    &error,
                )
                .await;
                return Err(error);
            }
            Err(error) => {
                let _ = tx.rollback().await;
                self.record_failure(
                    actor,
                    "role.permission.revoke",
                    Some(role_id),
                    None,
                    None,
                    &error,
                )
                .await;
                return Err(error);
            }
        };
        if role.is_system {
            let _ = tx.rollback().await;
            let error = RoleError::SystemProtected;
            self.record_failure(
                actor,
                "role.permission.revoke",
                Some(role.id),
                Some(&role),
                None,
                &error,
            )
            .await;
            return Err(error);
        }
        let permission =
            match crate::resource::tx::find_permission_by_id(&mut tx, permission_id).await {
                Ok(Some(permission)) => permission,
                Ok(None) => {
                    let _ = tx.rollback().await;
                    let error = RoleError::PermissionNotFound;
                    self.record_failure(
                        actor,
                        "role.permission.revoke",
                        Some(role.id),
                        Some(&role),
                        None,
                        &error,
                    )
                    .await;
                    return Err(error);
                }
                Err(error) => {
                    let _ = tx.rollback().await;
                    let error = map_catalog_error(error);
                    self.record_failure(
                        actor,
                        "role.permission.revoke",
                        Some(role.id),
                        Some(&role),
                        None,
                        &error,
                    )
                    .await;
                    return Err(error);
                }
            };
        if !permission.scope.matches_role_tenant(actor.tenant_id) {
            let _ = tx.rollback().await;
            let error = RoleError::PermissionNotAssignable;
            self.record_failure(
                actor,
                "role.permission.revoke",
                Some(role.id),
                Some(&role),
                None,
                &error,
            )
            .await;
            return Err(error);
        }
        let deleted = match repository::delete_role_permission(
            &mut tx,
            &domain,
            role.id,
            permission.id,
        )
        .await
        {
            Ok(deleted) => deleted,
            Err(error) => {
                let _ = tx.rollback().await;
                self.record_failure(
                    actor,
                    "role.permission.revoke",
                    Some(role.id),
                    Some(&role),
                    None,
                    &error,
                )
                .await;
                return Err(error);
            }
        };
        if deleted {
            let event = AuditEvent {
                id: audit_id,
                request_id: actor.request_id,
                tenant_id: actor.tenant_id,
                actor_type: actor.actor_type,
                actor_id: Some(actor.actor_id),
                action: "role.permission.revoke".into(),
                resource_type: "role".into(),
                resource_id: Some(role.id),
                before_data: Some(role_permission_audit_snapshot(&role, &permission)),
                after_data: None,
                result: AuditResult::Success,
                failure_reason: None,
                created_at: now,
            };
            if self.audit.record_success(&mut tx, &event).await.is_err() {
                let _ = tx.rollback().await;
                crate::error::internal("role.service");
                let error = RoleError::Internal;
                self.record_failure(
                    actor,
                    "role.permission.revoke",
                    Some(role.id),
                    Some(&role),
                    None,
                    &error,
                )
                .await;
                return Err(error);
            }
        }
        if let Err(error) = tx.commit().await {
            crate::error::sql_error("role.commit", error);
            crate::error::internal("role.service");
            let error = RoleError::Internal;
            self.record_failure(
                actor,
                "role.permission.revoke",
                Some(role.id),
                Some(&role),
                None,
                &error,
            )
            .await;
            return Err(error);
        }
        Ok(())
    }

    pub async fn list_member_roles_for_tenant(
        &self,
        context: &TenantContext,
        member_id: SnowflakeId,
    ) -> Result<Vec<Role>, RoleError> {
        crate::MemberService::new(self.pool.clone())
            .get_for_tenant(context, member_id)
            .await
            .map_err(map_member_error)?;
        self.list_member_roles_scoped(context.tenant_id(), member_id)
            .await
    }

    async fn list_member_roles_scoped(
        &self,
        tenant_id: SnowflakeId,
        member_id: SnowflakeId,
    ) -> Result<Vec<Role>, RoleError> {
        let domain = tenant_domain(tenant_id);
        let mut connection = self.pool.acquire().await.map_err(|error| {
            crate::error::sql_error("role.acquire", error);
            RoleError::Internal
        })?;
        repository::list_member_roles(&mut connection, &domain, tenant_id, member_id).await
    }

    pub async fn list_platform_user_roles(
        &self,
        user_id: SnowflakeId,
    ) -> Result<Vec<Role>, RoleError> {
        let mut connection = self.pool.acquire().await.map_err(|error| {
            crate::error::sql_error("role.acquire", error);
            RoleError::Internal
        })?;
        if !crate::user::tx::exists(&mut connection, user_id)
            .await
            .map_err(|_| RoleError::Internal)?
        {
            return Err(RoleError::NotFound);
        }
        repository::list_platform_user_roles(&mut connection, user_id).await
    }

    pub async fn assign_member_role_for_tenant(
        &self,
        context: &TenantContext,
        member_id: SnowflakeId,
        role_id: SnowflakeId,
        request_id: RequestId,
    ) -> Result<(), RoleError> {
        self.assign_member_role_scoped(
            context.tenant_id(),
            member_id,
            role_id,
            OperationActor::tenant(context, request_id),
        )
        .await
    }

    async fn assign_member_role_scoped(
        &self,
        tenant_id: SnowflakeId,
        member_id: SnowflakeId,
        role_id: SnowflakeId,
        actor: OperationActor,
    ) -> Result<(), RoleError> {
        let audit_id = self.next_id()?;
        let relation_id = self.next_id()?;
        let domain = tenant_domain(tenant_id);
        let now = Utc::now();
        let mut tx = self.pool.begin().await.map_err(|error| {
            crate::error::sql_error("role.begin", error);
            RoleError::Internal
        })?;
        let role = match self.lock_assignment_role(&mut tx, &domain, role_id).await {
            Ok(role) => role,
            Err(error) => {
                let _ = tx.rollback().await;
                self.record_failure(actor, "role.assign", Some(role_id), None, None, &error)
                    .await;
                return Err(error);
            }
        };
        let member = match crate::member::tx::lock_existing(&mut tx, tenant_id, member_id).await {
            Ok(member) => member,
            Err(error) => {
                let _ = tx.rollback().await;
                let error = match error {
                    MemberError::NotFound | MemberError::TenantNotFound => RoleError::NotFound,
                    _ => RoleError::Internal,
                };
                self.record_failure(
                    actor,
                    "role.assign",
                    Some(role.id),
                    Some(&role),
                    None,
                    &error,
                )
                .await;
                return Err(error);
            }
        };
        if member.status != MemberStatus::Active {
            let _ = tx.rollback().await;
            let error = RoleError::AssignmentTargetInvalid;
            self.record_failure(
                actor,
                "role.assign",
                Some(role.id),
                Some(&role),
                None,
                &error,
            )
            .await;
            return Err(error);
        }
        let inserted = match repository::insert_member_role(
            &mut tx,
            relation_id,
            tenant_id,
            &domain,
            member.id,
            role.id,
            actor.actor_id,
            now,
        )
        .await
        {
            Ok(inserted) => inserted,
            Err(error) => {
                let _ = tx.rollback().await;
                self.record_failure(
                    actor,
                    "role.assign",
                    Some(role.id),
                    Some(&role),
                    None,
                    &error,
                )
                .await;
                return Err(error);
            }
        };
        if inserted {
            let event = AuditEvent {
                id: audit_id,
                request_id: actor.request_id,
                tenant_id: actor.tenant_id,
                actor_type: actor.actor_type,
                actor_id: Some(actor.actor_id),
                action: "role.assign".into(),
                resource_type: "role".into(),
                resource_id: Some(role.id),
                before_data: None,
                after_data: Some(role_audit_snapshot(&role)),
                result: AuditResult::Success,
                failure_reason: None,
                created_at: now,
            };
            if self.audit.record_success(&mut tx, &event).await.is_err() {
                let _ = tx.rollback().await;
                crate::error::internal("role.service");
                let error = RoleError::Internal;
                self.record_failure(
                    actor,
                    "role.assign",
                    Some(role.id),
                    Some(&role),
                    None,
                    &error,
                )
                .await;
                return Err(error);
            }
        }
        if let Err(error) = tx.commit().await {
            crate::error::sql_error("role.commit", error);
            crate::error::internal("role.service");
            let error = RoleError::Internal;
            self.record_failure(
                actor,
                "role.assign",
                Some(role.id),
                Some(&role),
                None,
                &error,
            )
            .await;
            return Err(error);
        }
        Ok(())
    }

    pub async fn unassign_member_role_for_tenant(
        &self,
        context: &TenantContext,
        member_id: SnowflakeId,
        role_id: SnowflakeId,
        request_id: RequestId,
    ) -> Result<(), RoleError> {
        self.unassign_member_role_scoped(
            context.tenant_id(),
            member_id,
            role_id,
            OperationActor::tenant(context, request_id),
        )
        .await
    }

    async fn unassign_member_role_scoped(
        &self,
        tenant_id: SnowflakeId,
        member_id: SnowflakeId,
        role_id: SnowflakeId,
        actor: OperationActor,
    ) -> Result<(), RoleError> {
        let audit_id = self.next_id()?;
        let domain = tenant_domain(tenant_id);
        let now = Utc::now();
        let mut tx = self.pool.begin().await.map_err(|error| {
            crate::error::sql_error("role.begin", error);
            RoleError::Internal
        })?;
        let role = match self.lock_assignment_role(&mut tx, &domain, role_id).await {
            Ok(role) => role,
            Err(error) => {
                let _ = tx.rollback().await;
                self.record_failure(actor, "role.unassign", Some(role_id), None, None, &error)
                    .await;
                return Err(error);
            }
        };
        let member = match crate::member::tx::lock_existing(&mut tx, tenant_id, member_id).await {
            Ok(member) => member,
            Err(error) => {
                let _ = tx.rollback().await;
                let error = match error {
                    MemberError::NotFound | MemberError::TenantNotFound => RoleError::NotFound,
                    _ => RoleError::Internal,
                };
                self.record_failure(
                    actor,
                    "role.unassign",
                    Some(role.id),
                    Some(&role),
                    None,
                    &error,
                )
                .await;
                return Err(error);
            }
        };
        let deleted =
            match repository::delete_member_role(&mut tx, tenant_id, member.id, role.id).await {
                Ok(deleted) => deleted,
                Err(error) => {
                    let _ = tx.rollback().await;
                    self.record_failure(
                        actor,
                        "role.unassign",
                        Some(role.id),
                        Some(&role),
                        None,
                        &error,
                    )
                    .await;
                    return Err(error);
                }
            };
        if deleted {
            let event = AuditEvent {
                id: audit_id,
                request_id: actor.request_id,
                tenant_id: actor.tenant_id,
                actor_type: actor.actor_type,
                actor_id: Some(actor.actor_id),
                action: "role.unassign".into(),
                resource_type: "role".into(),
                resource_id: Some(role.id),
                before_data: Some(role_audit_snapshot(&role)),
                after_data: None,
                result: AuditResult::Success,
                failure_reason: None,
                created_at: now,
            };
            if self.audit.record_success(&mut tx, &event).await.is_err() {
                let _ = tx.rollback().await;
                crate::error::internal("role.service");
                let error = RoleError::Internal;
                self.record_failure(
                    actor,
                    "role.unassign",
                    Some(role.id),
                    Some(&role),
                    None,
                    &error,
                )
                .await;
                return Err(error);
            }
        }
        if let Err(error) = tx.commit().await {
            crate::error::sql_error("role.commit", error);
            crate::error::internal("role.service");
            let error = RoleError::Internal;
            self.record_failure(
                actor,
                "role.unassign",
                Some(role.id),
                Some(&role),
                None,
                &error,
            )
            .await;
            return Err(error);
        }
        Ok(())
    }

    pub async fn assign_platform_user_role(
        &self,
        user_id: SnowflakeId,
        role_id: SnowflakeId,
        actor: crate::AuditActor,
    ) -> Result<(), RoleError> {
        self.assign_platform_user_role_scoped(user_id, role_id, OperationActor::platform(actor))
            .await
    }

    async fn assign_platform_user_role_scoped(
        &self,
        user_id: SnowflakeId,
        role_id: SnowflakeId,
        actor: OperationActor,
    ) -> Result<(), RoleError> {
        let audit_id = self.next_id()?;
        let relation_id = self.next_id()?;
        let now = Utc::now();
        let mut tx = self.pool.begin().await.map_err(|error| {
            crate::error::sql_error("role.begin", error);
            RoleError::Internal
        })?;
        let role = match repository::lock_by_id(&mut tx, "platform", role_id).await {
            Ok(Some(role)) => role,
            Ok(None) => {
                let _ = tx.rollback().await;
                let error = RoleError::NotFound;
                self.record_failure(actor, "role.assign", Some(role_id), None, None, &error)
                    .await;
                return Err(error);
            }
            Err(error) => {
                let _ = tx.rollback().await;
                self.record_failure(actor, "role.assign", Some(role_id), None, None, &error)
                    .await;
                return Err(error);
            }
        };
        let user = match crate::user::tx::lock_existing(&mut tx, user_id).await {
            Ok(user) => user,
            Err(error) => {
                let _ = tx.rollback().await;
                let error = map_user_error(error);
                self.record_failure(
                    actor,
                    "role.assign",
                    Some(role.id),
                    Some(&role),
                    None,
                    &error,
                )
                .await;
                return Err(error);
            }
        };
        if user.status != UserStatus::Active {
            let _ = tx.rollback().await;
            let error = RoleError::AssignmentTargetInvalid;
            self.record_failure(
                actor,
                "role.assign",
                Some(role.id),
                Some(&role),
                None,
                &error,
            )
            .await;
            return Err(error);
        }
        let inserted = match repository::insert_platform_user_role(
            &mut tx,
            relation_id,
            user_id,
            "platform",
            role.id,
            actor.actor_id,
            now,
        )
        .await
        {
            Ok(inserted) => inserted,
            Err(error) => {
                let _ = tx.rollback().await;
                self.record_failure(
                    actor,
                    "role.assign",
                    Some(role.id),
                    Some(&role),
                    None,
                    &error,
                )
                .await;
                return Err(error);
            }
        };
        if inserted {
            let event = AuditEvent {
                id: audit_id,
                request_id: actor.request_id,
                tenant_id: None,
                actor_type: actor.actor_type,
                actor_id: Some(actor.actor_id),
                action: "role.assign".into(),
                resource_type: "role".into(),
                resource_id: Some(role.id),
                before_data: None,
                after_data: Some(role_audit_snapshot(&role)),
                result: AuditResult::Success,
                failure_reason: None,
                created_at: now,
            };
            if self.audit.record_success(&mut tx, &event).await.is_err() {
                let _ = tx.rollback().await;
                crate::error::internal("role.service");
                let error = RoleError::Internal;
                self.record_failure(
                    actor,
                    "role.assign",
                    Some(role.id),
                    Some(&role),
                    None,
                    &error,
                )
                .await;
                return Err(error);
            }
        }
        if let Err(error) = tx.commit().await {
            crate::error::sql_error("role.commit", error);
            crate::error::internal("role.service");
            let error = RoleError::Internal;
            self.record_failure(
                actor,
                "role.assign",
                Some(role.id),
                Some(&role),
                None,
                &error,
            )
            .await;
            return Err(error);
        }
        Ok(())
    }

    pub async fn unassign_platform_user_role(
        &self,
        user_id: SnowflakeId,
        role_id: SnowflakeId,
        actor: crate::AuditActor,
    ) -> Result<(), RoleError> {
        self.unassign_platform_user_role_scoped(user_id, role_id, OperationActor::platform(actor))
            .await
    }

    async fn unassign_platform_user_role_scoped(
        &self,
        user_id: SnowflakeId,
        role_id: SnowflakeId,
        actor: OperationActor,
    ) -> Result<(), RoleError> {
        let audit_id = self.next_id()?;
        let now = Utc::now();
        let mut tx = self.pool.begin().await.map_err(|error| {
            crate::error::sql_error("role.begin", error);
            RoleError::Internal
        })?;
        let role = match repository::lock_by_id(&mut tx, "platform", role_id).await {
            Ok(Some(role)) => role,
            Ok(None) => {
                let _ = tx.rollback().await;
                let error = RoleError::NotFound;
                self.record_failure(actor, "role.unassign", Some(role_id), None, None, &error)
                    .await;
                return Err(error);
            }
            Err(error) => {
                let _ = tx.rollback().await;
                self.record_failure(actor, "role.unassign", Some(role_id), None, None, &error)
                    .await;
                return Err(error);
            }
        };
        let user = match crate::user::tx::lock_existing(&mut tx, user_id).await {
            Ok(user) => user,
            Err(error) => {
                let _ = tx.rollback().await;
                let error = map_user_error(error);
                self.record_failure(
                    actor,
                    "role.unassign",
                    Some(role.id),
                    Some(&role),
                    None,
                    &error,
                )
                .await;
                return Err(error);
            }
        };
        let deleted = match repository::delete_platform_user_role(&mut tx, user.id, role.id).await {
            Ok(deleted) => deleted,
            Err(error) => {
                let _ = tx.rollback().await;
                self.record_failure(
                    actor,
                    "role.unassign",
                    Some(role.id),
                    Some(&role),
                    None,
                    &error,
                )
                .await;
                return Err(error);
            }
        };
        if deleted {
            let event = AuditEvent {
                id: audit_id,
                request_id: actor.request_id,
                tenant_id: None,
                actor_type: actor.actor_type,
                actor_id: Some(actor.actor_id),
                action: "role.unassign".into(),
                resource_type: "role".into(),
                resource_id: Some(role.id),
                before_data: Some(role_audit_snapshot(&role)),
                after_data: None,
                result: AuditResult::Success,
                failure_reason: None,
                created_at: now,
            };
            if self.audit.record_success(&mut tx, &event).await.is_err() {
                let _ = tx.rollback().await;
                crate::error::internal("role.service");
                let error = RoleError::Internal;
                self.record_failure(
                    actor,
                    "role.unassign",
                    Some(role.id),
                    Some(&role),
                    None,
                    &error,
                )
                .await;
                return Err(error);
            }
        }
        if let Err(error) = tx.commit().await {
            crate::error::sql_error("role.commit", error);
            crate::error::internal("role.service");
            let error = RoleError::Internal;
            self.record_failure(
                actor,
                "role.unassign",
                Some(role.id),
                Some(&role),
                None,
                &error,
            )
            .await;
            return Err(error);
        }
        Ok(())
    }

    pub async fn has_active_platform_role(&self, user_id: SnowflakeId) -> Result<bool, RoleError> {
        let mut connection = self.pool.acquire().await.map_err(|error| {
            crate::error::sql_error("role.acquire", error);
            RoleError::Internal
        })?;
        repository::has_active_platform_role(&mut connection, user_id).await
    }

    async fn lock_assignment_role(
        &self,
        connection: &mut PgConnection,
        domain: &str,
        role_id: SnowflakeId,
    ) -> Result<Role, RoleError> {
        repository::lock_by_id(connection, domain, role_id)
            .await?
            .ok_or(RoleError::NotFound)
    }

    pub async fn sync_system_roles(&self) -> Result<(), RoleError> {
        system::validate_template(&system::PLATFORM_ADMIN)?;
        system::validate_template(&system::TENANT_ADMIN)?;
        let mut tx = self.pool.begin().await.map_err(|error| {
            crate::error::sql_error("role.begin", error);
            RoleError::Internal
        })?;
        let result = self
            .sync_role_templates(&mut tx, &system::PLATFORM_ADMIN, &system::TENANT_ADMIN)
            .await;
        match result {
            Ok(()) => tx.commit().await.map_err(|error| {
                crate::error::sql_error("role.commit", error);
                RoleError::Internal
            }),
            Err(error) => {
                let _ = tx.rollback().await;
                Err(error)
            }
        }
    }

    /// Local trusted bootstrap used by `api-server seed --platform-admin-user-id`.
    pub async fn bootstrap_platform_admin(&self, user_id: SnowflakeId) -> Result<(), RoleError> {
        let request_id = RequestId::now_v7();
        let now = Utc::now();
        let grantor = SnowflakeId::try_from(SYSTEM_GRANTOR_ID).map_err(|_| {
            crate::error::internal("role.service");
            RoleError::Internal
        })?;
        let mut tx = self.pool.begin().await.map_err(|error| {
            crate::error::sql_error("role.begin", error);
            RoleError::Internal
        })?;
        let result = async {
            let user = crate::user::tx::lock_existing(&mut tx, user_id)
                .await
                .map_err(map_user_error)?;
            if user.status != UserStatus::Active {
                return Err(RoleError::AssignmentTargetInvalid);
            }
            let role = repository::find_by_code(&mut tx, "platform", system::PLATFORM_ADMIN.code)
                .await?
                .ok_or(RoleError::NotFound)?;
            if !role.is_system || role.tenant_id.is_some() || role.status != RoleStatus::Active {
                return Err(RoleError::AssignmentTargetInvalid);
            }
            let inserted = repository::insert_platform_user_role(
                &mut tx,
                self.next_id()?,
                user_id,
                "platform",
                role.id,
                grantor,
                now,
            )
            .await?;
            if inserted {
                let event = AuditEvent {
                    id: self.next_id()?,
                    request_id,
                    tenant_id: None,
                    actor_type: ActorType::System,
                    actor_id: None,
                    action: "role.assign".into(),
                    resource_type: "role".into(),
                    resource_id: Some(role.id),
                    before_data: None,
                    after_data: Some(json!({
                        "code": role.code,
                        "status": role.status.as_str(),
                        "version": role.version,
                    })),
                    result: AuditResult::Success,
                    failure_reason: None,
                    created_at: now,
                };
                self.audit
                    .record_success(&mut tx, &event)
                    .await
                    .map_err(|_| {
                        crate::error::internal("role.service");
                        RoleError::Internal
                    })?;
            }
            Ok(())
        }
        .await;
        match result {
            Ok(()) => tx.commit().await.map_err(|error| {
                crate::error::sql_error("role.commit", error);
                RoleError::Internal
            }),
            Err(error) => {
                let _ = tx.rollback().await;
                self.record_system_failure(
                    request_id,
                    None,
                    "role.assign",
                    "role",
                    None,
                    error.failure_reason(),
                )
                .await;
                Err(error)
            }
        }
    }

    /// Local trusted bootstrap used by `api-server seed` for a tenant's first administrator.
    pub async fn bootstrap_tenant_admin(
        &self,
        tenant_id: SnowflakeId,
        user_id: SnowflakeId,
    ) -> Result<(), RoleError> {
        let request_id = RequestId::now_v7();
        let now = Utc::now();
        let grantor = SnowflakeId::try_from(SYSTEM_GRANTOR_ID).map_err(|_| {
            crate::error::internal("role.service");
            RoleError::Internal
        })?;
        let mut tx = self.pool.begin().await.map_err(|error| {
            crate::error::sql_error("role.begin", error);
            RoleError::Internal
        })?;
        let result = async {
            let tenant = crate::tenant::tx::lock_existing(&mut tx, tenant_id)
                .await
                .map_err(map_tenant_error)?;
            if tenant.status != TenantStatus::Active {
                return Err(RoleError::AssignmentTargetInvalid);
            }
            let user = crate::user::tx::lock_existing(&mut tx, user_id)
                .await
                .map_err(map_user_error)?;
            if user.status != UserStatus::Active {
                return Err(RoleError::AssignmentTargetInvalid);
            }
            let domain = tenant_domain(tenant_id);
            let role = repository::find_by_code(&mut tx, &domain, system::TENANT_ADMIN.code)
                .await?
                .ok_or(RoleError::NotFound)?;
            if !role.is_system
                || role.tenant_id != Some(tenant_id)
                || role.status != RoleStatus::Active
            {
                return Err(RoleError::AssignmentTargetInvalid);
            }
            let member = match crate::member::tx::lock_by_tenant_user(&mut tx, tenant_id, user_id)
                .await
                .map_err(map_member_error)?
            {
                Some(member) if member.status == MemberStatus::Active => member,
                Some(_) => return Err(RoleError::AssignmentTargetInvalid),
                None => {
                    let member = crate::member::tx::insert_active(
                        &mut tx,
                        self.next_id()?,
                        tenant_id,
                        user_id,
                        now,
                    )
                    .await
                    .map_err(map_member_error)?;
                    let event = AuditEvent {
                        id: self.next_id()?,
                        request_id,
                        tenant_id: Some(tenant_id),
                        actor_type: ActorType::System,
                        actor_id: None,
                        action: "member.create".into(),
                        resource_type: "member".into(),
                        resource_id: Some(member.id),
                        before_data: None,
                        after_data: Some(json!({"status": member.status.as_str()})),
                        result: AuditResult::Success,
                        failure_reason: None,
                        created_at: now,
                    };
                    self.audit
                        .record_success(&mut tx, &event)
                        .await
                        .map_err(|_| RoleError::Internal)?;
                    member
                }
            };
            let inserted = repository::insert_member_role(
                &mut tx,
                self.next_id()?,
                tenant_id,
                &domain,
                member.id,
                role.id,
                grantor,
                now,
            )
            .await?;
            if inserted {
                let event = AuditEvent {
                    id: self.next_id()?,
                    request_id,
                    tenant_id: Some(tenant_id),
                    actor_type: ActorType::System,
                    actor_id: None,
                    action: "role.assign".into(),
                    resource_type: "role".into(),
                    resource_id: Some(role.id),
                    before_data: None,
                    after_data: Some(role_audit_snapshot(&role)),
                    result: AuditResult::Success,
                    failure_reason: None,
                    created_at: now,
                };
                self.audit
                    .record_success(&mut tx, &event)
                    .await
                    .map_err(|_| RoleError::Internal)?;
            }
            Ok(())
        }
        .await;
        match result {
            Ok(()) => tx.commit().await.map_err(|error| {
                crate::error::sql_error("role.commit", error);
                RoleError::Internal
            }),
            Err(error) => {
                let _ = tx.rollback().await;
                self.record_system_failure(
                    request_id,
                    Some(tenant_id),
                    "tenant.bootstrap",
                    "tenant",
                    Some(tenant_id),
                    error.failure_reason(),
                )
                .await;
                Err(error)
            }
        }
    }

    async fn sync_role_templates(
        &self,
        connection: &mut PgConnection,
        platform_template: &SystemRoleTemplate,
        tenant_template: &SystemRoleTemplate,
    ) -> Result<(), RoleError> {
        sqlx::query("SELECT pg_advisory_xact_lock($1)")
            .bind(ROLE_SYNC_LOCK)
            .execute(&mut *connection)
            .await
            .map_err(|_| {
                crate::error::internal("role.service");
                RoleError::Internal
            })?;
        let now = Utc::now();
        let grantor = SnowflakeId::try_from(SYSTEM_GRANTOR_ID).map_err(|_| {
            crate::error::internal("role.service");
            RoleError::Internal
        })?;
        let platform_permissions =
            crate::resource::tx::list_active_permissions(connection, ResourceScope::Platform)
                .await
                .map_err(map_catalog_error)?;
        let tenant_permissions =
            crate::resource::tx::list_active_permissions(connection, ResourceScope::Tenant)
                .await
                .map_err(map_catalog_error)?;

        self.sync_role_definition(
            connection,
            None,
            "platform",
            platform_template,
            platform_template.permissions,
            &platform_permissions,
            now,
            grantor,
        )
        .await?;

        let tenant_ids = crate::tenant::tx::list_ids(connection)
            .await
            .map_err(map_tenant_error)?;
        for tenant_id in tenant_ids {
            let domain = tenant_domain(tenant_id);
            self.sync_role_definition(
                connection,
                Some(tenant_id),
                &domain,
                tenant_template,
                tenant_template.permissions,
                &tenant_permissions,
                now,
                grantor,
            )
            .await?;
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    async fn sync_role_definition(
        &self,
        connection: &mut PgConnection,
        tenant_id: Option<SnowflakeId>,
        domain: &str,
        template: &SystemRoleTemplate,
        permission_codes: &[&str],
        available_permissions: &[Permission],
        now: DateTime<Utc>,
        grantor: SnowflakeId,
    ) -> Result<Role, RoleError> {
        let mut desired_permissions = Vec::with_capacity(permission_codes.len());
        for code in permission_codes {
            let permission = available_permissions
                .iter()
                .find(|permission| permission.code == *code)
                .ok_or(RoleError::PermissionNotFound)?;
            desired_permissions.push(permission);
        }

        let role_id = self.next_id()?;
        let (role, _) = repository::upsert_system_role(
            connection,
            role_id,
            tenant_id,
            domain,
            template.code,
            template.name,
            Some(template.description),
            now,
        )
        .await?;
        let current_ids = repository::list_role_permission_ids(connection, domain, role.id).await?;
        for permission_id in &current_ids {
            if !desired_permissions
                .iter()
                .any(|permission| permission.id == *permission_id)
            {
                repository::delete_role_permission(connection, domain, role.id, *permission_id)
                    .await?;
            }
        }
        for permission in desired_permissions {
            if !current_ids.contains(&permission.id) {
                let relation_id = self.next_id()?;
                repository::insert_role_permission(
                    connection,
                    relation_id,
                    tenant_id,
                    domain,
                    role.id,
                    permission.id,
                    grantor,
                    now,
                )
                .await?;
            }
        }
        Ok(role)
    }

    fn next_id(&self) -> Result<SnowflakeId, RoleError> {
        self.ids.next_id().map_err(|_| {
            crate::error::internal("role.service");
            RoleError::Internal
        })
    }

    #[allow(clippy::too_many_arguments)]
    async fn record_failure(
        &self,
        actor: OperationActor,
        action: &'static str,
        resource_id: Option<SnowflakeId>,
        before: Option<&Role>,
        requested_status: Option<&'static str>,
        error: &RoleError,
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
            resource_type: "role".into(),
            resource_id,
            before_data: before.map(role_audit_snapshot),
            after_data: requested_status.map(|status| json!({"status": status})),
            result: AuditResult::Failure,
            failure_reason: Some(error.failure_reason()),
            created_at: Utc::now(),
        };
        let _ = self.audit.record_failure(&event).await;
    }

    async fn record_system_failure(
        &self,
        request_id: RequestId,
        tenant_id: Option<SnowflakeId>,
        action: &'static str,
        resource_type: &'static str,
        resource_id: Option<SnowflakeId>,
        failure_reason: crate::FailureReason,
    ) {
        let Ok(id) = self.ids.next_id() else {
            return;
        };
        let event = AuditEvent {
            id,
            request_id,
            tenant_id,
            actor_type: ActorType::System,
            actor_id: None,
            action: action.into(),
            resource_type: resource_type.into(),
            resource_id,
            before_data: None,
            after_data: None,
            result: AuditResult::Failure,
            failure_reason: Some(failure_reason),
            created_at: Utc::now(),
        };
        let _ = self.audit.record_failure(&event).await;
    }
}

fn role_audit_snapshot(role: &Role) -> serde_json::Value {
    json!({
        "code": role.code,
        "name": role.name,
        "status": role.status.as_str(),
        "version": role.version,
    })
}

fn role_permission_audit_snapshot(role: &Role, permission: &Permission) -> serde_json::Value {
    json!({
        "code": permission.code,
        "name": role.name,
        "status": permission.status.as_str(),
        "version": role.version,
    })
}

fn scope_for_tenant(tenant_id: Option<SnowflakeId>) -> ResourceScope {
    match tenant_id {
        None => ResourceScope::Platform,
        Some(_) => ResourceScope::Tenant,
    }
}

fn map_catalog_error(error: ResourceError) -> RoleError {
    match error {
        ResourceError::Internal => RoleError::Internal,
        _ => RoleError::PermissionNotFound,
    }
}

fn map_tenant_error(error: TenantError) -> RoleError {
    match error {
        TenantError::NotFound => RoleError::TenantNotFound,
        _ => RoleError::Internal,
    }
}

fn map_user_error(error: UserError) -> RoleError {
    match error {
        UserError::NotFound => RoleError::AssignmentTargetInvalid,
        _ => RoleError::Internal,
    }
}

fn map_member_error(error: MemberError) -> RoleError {
    match error {
        MemberError::NotFound | MemberError::TenantNotFound => RoleError::NotFound,
        _ => RoleError::Internal,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AuditResult, AuditService, CatalogService, RoleStatus};
    use iam_database::PgPool;
    use iam_http::{
        IdentityEvidence, Principal, RoutePolicy, Security, SecurityBackend, SecurityError,
        TenantContext,
    };

    fn services(pool: PgPool) -> (CatalogService, RoleService) {
        let ids = Arc::new(SnowflakeGenerator::new(41).unwrap());
        let audit = AuditService::new(pool.clone());
        let catalog = CatalogService::new(pool.clone(), ids.clone(), audit.clone());
        let roles = RoleService::new(pool.clone(), ids, audit);
        (catalog, roles)
    }

    struct TenantSecurity {
        user_id: SnowflakeId,
        tenant_id: SnowflakeId,
        member_id: SnowflakeId,
    }

    impl SecurityBackend for TenantSecurity {
        async fn authenticate(
            &self,
            token: Option<&str>,
        ) -> Result<IdentityEvidence, SecurityError> {
            if token != Some("verified") {
                return Err(SecurityError::Unauthorized);
            }
            Ok(IdentityEvidence {
                user_id: self.user_id,
                tenant_id: Some(self.tenant_id),
                internal: false,
            })
        }

        async fn validate_user(&self, _: SnowflakeId) -> Result<(), SecurityError> {
            Ok(())
        }

        async fn platform_access(&self, _: SnowflakeId) -> Result<(), SecurityError> {
            Err(SecurityError::Forbidden)
        }

        async fn membership(
            &self,
            _: SnowflakeId,
            _: SnowflakeId,
        ) -> Result<SnowflakeId, SecurityError> {
            Ok(self.member_id)
        }

        async fn authorize(&self, _: &Principal, _: &str) -> Result<(), SecurityError> {
            Ok(())
        }
    }

    async fn tenant_context(tenant: i64, user: i64, member: i64) -> TenantContext {
        let security = Security::new(TenantSecurity {
            user_id: SnowflakeId::try_from(user).unwrap(),
            tenant_id: SnowflakeId::try_from(tenant).unwrap(),
            member_id: SnowflakeId::try_from(member).unwrap(),
        });
        let principal = security
            .establish(RoutePolicy::Tenant, Some("verified"))
            .await
            .unwrap()
            .unwrap();
        principal.tenant().unwrap().clone()
    }

    fn platform_actor(user: i64) -> crate::AuditActor {
        crate::AuditActor {
            request_id: RequestId::now_v7(),
            actor_id: SnowflakeId::try_from(user).unwrap(),
        }
    }

    fn sid(value: i64) -> SnowflakeId {
        SnowflakeId::try_from(value).unwrap()
    }

    fn new_role(code: &str, name: &str, description: Option<&str>) -> NewRole {
        NewRole {
            code: code.into(),
            name: name.into(),
            description: description.map(str::to_owned),
        }
    }

    async fn seed_fixtures(pool: &PgPool) {
        sqlx::query(
            "INSERT INTO tenants (id, code, name) VALUES \
             (1, 'tenant-a', 'Tenant A'), (2, 'tenant-b', 'Tenant B')",
        )
        .execute(pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO users (id, username, email, status) VALUES \
             (10, 'tenant.a', 'tenant.a@example.com', 'active'), \
             (20, 'tenant.b', 'tenant.b@example.com', 'active'), \
             (30, 'platform.admin', 'platform.admin@example.com', 'active')",
        )
        .execute(pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO tenant_members (id, tenant_id, user_id) VALUES \
             (100, 1, 10), (101, 2, 20)",
        )
        .execute(pool)
        .await
        .unwrap();
    }

    #[sqlx::test(migrator = "iam_database::MIGRATOR")]
    async fn initial_data_matches_current_catalog_and_templates_and_seed_is_idempotent(
        pool: PgPool,
    ) {
        use crate::resource::PERMISSION_DEFINITIONS;

        let frozen: (i64, i64, i64, i64) = sqlx::query_as(
            "SELECT \
             (SELECT count(*) FROM resources WHERE status = 'active'), \
             (SELECT count(*) FROM permissions WHERE status = 'active'), \
             (SELECT count(*) FROM role_permissions WHERE domain = 'platform'), \
             (SELECT count(*) FROM role_permissions WHERE domain LIKE 'tenant:%')",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(frozen, (10, 28, 17, 11));

        let (catalog, roles) = services(pool.clone());
        catalog.sync().await.unwrap();
        roles.sync_system_roles().await.unwrap();

        let resources: Vec<(String, String, String, Option<String>, String)> = sqlx::query_as(
            "SELECT code,name,scope,description,status FROM resources \
             WHERE status = 'active' ORDER BY code",
        )
        .fetch_all(&pool)
        .await
        .unwrap();
        let mut expected_resources = std::collections::BTreeMap::new();
        for definition in PERMISSION_DEFINITIONS {
            expected_resources.insert(
                definition.resource_code,
                (
                    definition.resource_code.to_owned(),
                    definition.resource_name.to_owned(),
                    definition.scope.as_str().to_owned(),
                    Some(definition.resource_description.to_owned()),
                    "active".to_owned(),
                ),
            );
        }
        assert_eq!(
            resources,
            expected_resources.into_values().collect::<Vec<_>>()
        );
        let disabled_resources: Vec<String> = sqlx::query_scalar(
            "SELECT code FROM resources WHERE status = 'disabled' ORDER BY code",
        )
        .fetch_all(&pool)
        .await
        .unwrap();
        assert!(disabled_resources.is_empty());

        let permissions: Vec<(String, String, String, String, Option<String>)> = sqlx::query_as(
            "SELECT p.code,r.code,p.action,p.status,p.description FROM permissions p \
             JOIN resources r ON r.id=p.resource_id WHERE p.status = 'active' ORDER BY p.code",
        )
        .fetch_all(&pool)
        .await
        .unwrap();
        let mut expected_permissions: Vec<_> = PERMISSION_DEFINITIONS
            .iter()
            .map(|d| {
                (
                    d.code().unwrap(),
                    d.resource_code.to_owned(),
                    d.action.to_owned(),
                    "active".to_owned(),
                    None,
                )
            })
            .collect();
        expected_permissions.sort();
        assert_eq!(permissions, expected_permissions);
        let disabled_permissions: Vec<String> = sqlx::query_scalar(
            "SELECT code FROM permissions WHERE status = 'disabled' ORDER BY code",
        )
        .fetch_all(&pool)
        .await
        .unwrap();
        assert!(disabled_permissions.is_empty());
        for template in [system::PLATFORM_ADMIN, system::TENANT_ADMIN] {
            let role: (String, String, bool, String, i64) = sqlx::query_as(
                "SELECT name,description,is_system,status,version FROM roles WHERE code=$1",
            )
            .bind(template.code)
            .fetch_one(&pool)
            .await
            .unwrap();
            assert_eq!(
                role,
                (
                    template.name.into(),
                    template.description.into(),
                    true,
                    "active".into(),
                    1
                )
            );
            let grants: Vec<String> = sqlx::query_scalar(
                "SELECT p.code FROM role_permissions rp JOIN roles r ON r.id=rp.role_id JOIN permissions p ON p.id=rp.permission_id WHERE r.code=$1 ORDER BY p.code"
            ).bind(template.code).fetch_all(&pool).await.unwrap();
            let mut expected = template.permissions.to_vec();
            expected.sort();
            assert_eq!(grants, expected);
        }
        async fn snapshot(pool: &PgPool) -> Vec<String> {
            sqlx::query_scalar("SELECT 'resource:' || row_to_json(r)::text FROM resources r UNION ALL SELECT 'permission:' || row_to_json(p)::text FROM permissions p UNION ALL SELECT 'role:' || row_to_json(r)::text FROM roles r UNION ALL SELECT 'grant:' || row_to_json(g)::text FROM role_permissions g UNION ALL SELECT 'audit:' || row_to_json(a)::text FROM audit_events a ORDER BY 1")
                .fetch_all(pool).await.unwrap()
        }
        let before = snapshot(&pool).await;
        for _ in 0..2 {
            catalog.sync().await.unwrap();
            roles.sync_system_roles().await.unwrap();
        }
        assert_eq!(snapshot(&pool).await, before);
    }

    #[sqlx::test(migrator = "crate::HISTORICAL_MIGRATOR")]
    async fn system_roles_sync_idempotently_with_explicit_scoped_permissions(pool: PgPool) {
        seed_fixtures(&pool).await;
        let (catalog, roles) = services(pool.clone());
        catalog.sync().await.unwrap();
        roles.sync_system_roles().await.unwrap();

        let role_rows: Vec<(Option<i64>, String, bool, i64)> = sqlx::query_as(
            "SELECT tenant_id, code, is_system, version FROM roles \
             ORDER BY domain, code",
        )
        .fetch_all(&pool)
        .await
        .unwrap();
        assert_eq!(
            role_rows,
            vec![
                (None, "platform_admin".into(), true, 1),
                (Some(1), "tenant_admin".into(), true, 1),
                (Some(2), "tenant_admin".into(), true, 1),
            ]
        );

        let platform_codes: Vec<String> = sqlx::query_scalar(
            "SELECT p.code FROM role_permissions rp \
             JOIN roles r ON r.id = rp.role_id AND r.domain = rp.domain \
             JOIN permissions p ON p.id = rp.permission_id \
             WHERE rp.domain = 'platform' ORDER BY p.code",
        )
        .fetch_all(&pool)
        .await
        .unwrap();
        let mut expected_platform = system::PLATFORM_ADMIN.permissions.to_vec();
        expected_platform.sort_unstable();
        assert_eq!(
            platform_codes,
            expected_platform
                .into_iter()
                .map(str::to_owned)
                .collect::<Vec<_>>()
        );
        for tenant in [1_i64, 2_i64] {
            let domain = format!("tenant:{tenant}");
            let tenant_codes: Vec<String> = sqlx::query_scalar(
                "SELECT p.code FROM role_permissions rp \
                 JOIN roles r ON r.id = rp.role_id AND r.domain = rp.domain \
                 JOIN permissions p ON p.id = rp.permission_id \
                 WHERE rp.domain = $1 ORDER BY p.code",
            )
            .bind(&domain)
            .fetch_all(&pool)
            .await
            .unwrap();
            let mut expected_tenant = system::TENANT_ADMIN.permissions.to_vec();
            expected_tenant.sort_unstable();
            assert_eq!(
                tenant_codes,
                expected_tenant
                    .into_iter()
                    .map(str::to_owned)
                    .collect::<Vec<_>>()
            );
        }

        let before_ids: Vec<i64> =
            sqlx::query_scalar("SELECT id FROM role_permissions ORDER BY id")
                .fetch_all(&pool)
                .await
                .unwrap();
        roles.sync_system_roles().await.unwrap();
        let after_ids: Vec<i64> = sqlx::query_scalar("SELECT id FROM role_permissions ORDER BY id")
            .fetch_all(&pool)
            .await
            .unwrap();
        assert_eq!(before_ids, after_ids);
        let role_rows_after: Vec<(Option<i64>, String, bool, i64)> = sqlx::query_as(
            "SELECT tenant_id, code, is_system, version FROM roles \
             ORDER BY domain, code",
        )
        .fetch_all(&pool)
        .await
        .unwrap();
        assert_eq!(role_rows_after, role_rows);
    }

    #[sqlx::test(migrator = "crate::HISTORICAL_MIGRATOR")]
    async fn template_removal_revokes_permissions_and_repeated_sync_restores_them(pool: PgPool) {
        sqlx::query("INSERT INTO tenants (id, code, name) VALUES (1, 'tenant-a', 'Tenant A')")
            .execute(&pool)
            .await
            .unwrap();
        let (catalog, roles) = services(pool.clone());
        catalog.sync().await.unwrap();
        roles.sync_system_roles().await.unwrap();
        let domain = "tenant:1";

        let reduced: Vec<&str> = system::TENANT_ADMIN
            .permissions
            .iter()
            .copied()
            .filter(|code| *code != "iam:role:assign")
            .collect();
        let mut tx = pool.begin().await.unwrap();
        let permissions =
            crate::resource::tx::list_active_permissions(&mut tx, ResourceScope::Tenant)
                .await
                .unwrap();
        let grantor = SnowflakeId::try_from(SYSTEM_GRANTOR_ID).unwrap();
        roles
            .sync_role_definition(
                &mut tx,
                Some("1".parse().unwrap()),
                domain,
                &system::TENANT_ADMIN,
                &reduced,
                &permissions,
                Utc::now(),
                grantor,
            )
            .await
            .unwrap();
        tx.commit().await.unwrap();

        let remaining: Vec<String> = sqlx::query_scalar(
            "SELECT p.code FROM role_permissions rp \
             JOIN roles r ON r.id = rp.role_id AND r.domain = rp.domain \
             JOIN permissions p ON p.id = rp.permission_id \
             WHERE rp.domain = $1 ORDER BY p.code",
        )
        .bind(domain)
        .fetch_all(&pool)
        .await
        .unwrap();
        assert_eq!(remaining.len(), 10);
        assert!(!remaining.iter().any(|code| code == "iam:role:assign"));

        roles.sync_system_roles().await.unwrap();
        let restored: Vec<String> = sqlx::query_scalar(
            "SELECT p.code FROM role_permissions rp \
             JOIN roles r ON r.id = rp.role_id AND r.domain = rp.domain \
             JOIN permissions p ON p.id = rp.permission_id \
             WHERE rp.domain = $1 ORDER BY p.code",
        )
        .bind(domain)
        .fetch_all(&pool)
        .await
        .unwrap();
        assert_eq!(restored.len(), 11);
        assert!(restored.iter().any(|code| code == "iam:role:assign"));
    }

    #[sqlx::test(migrator = "crate::HISTORICAL_MIGRATOR")]
    async fn non_system_same_code_conflict_rolls_back_entire_sync(pool: PgPool) {
        sqlx::query("INSERT INTO tenants (id, code, name) VALUES (1, 'tenant-a', 'Tenant A')")
            .execute(&pool)
            .await
            .unwrap();
        let (catalog, roles) = services(pool.clone());
        catalog.sync().await.unwrap();
        sqlx::query(
            "INSERT INTO roles (id, tenant_id, domain, code, name, is_system) \
             VALUES (9301, 1, 'tenant:1', 'tenant_admin', 'Custom Admin', FALSE)",
        )
        .execute(&pool)
        .await
        .unwrap();

        assert!(matches!(
            roles.sync_system_roles().await,
            Err(RoleError::CodeConflict)
        ));
        let (role_count, system_count, relation_count): (i64, i64, i64) = sqlx::query_as(
            "SELECT \
             (SELECT count(*) FROM roles), \
             (SELECT count(*) FROM roles WHERE is_system), \
             (SELECT count(*) FROM role_permissions)",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!((role_count, system_count, relation_count), (1, 0, 0));
    }

    #[sqlx::test(migrator = "crate::HISTORICAL_MIGRATOR")]
    async fn repository_mutations_and_database_trigger_protect_system_roles(pool: PgPool) {
        sqlx::query("INSERT INTO tenants (id, code, name) VALUES (1, 'tenant-a', 'Tenant A')")
            .execute(&pool)
            .await
            .unwrap();
        let (catalog, roles) = services(pool.clone());
        catalog.sync().await.unwrap();
        roles.sync_system_roles().await.unwrap();
        let (role_id, original_name, original_version): (i64, String, i64) = sqlx::query_as(
            "SELECT id, name, version FROM roles WHERE domain = 'tenant:1' AND code = 'tenant_admin'",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        let role_id = SnowflakeId::try_from(role_id).unwrap();
        let mut connection = pool.acquire().await.unwrap();
        let updated = repository::update(
            &mut connection,
            "tenant:1",
            role_id,
            original_version,
            "Compromised",
            None,
            RoleStatus::Active,
            Utc::now(),
        )
        .await
        .unwrap();
        assert!(updated.is_none());
        let deleted = repository::delete(&mut connection, "tenant:1", role_id, original_version)
            .await
            .unwrap();
        assert!(!deleted);
        drop(connection);

        let raw_delete = sqlx::query("DELETE FROM roles WHERE id = $1")
            .bind(role_id.get())
            .execute(&pool)
            .await;
        assert!(raw_delete.is_err());
        let (name, version, is_system): (String, i64, bool) =
            sqlx::query_as("SELECT name, version, is_system FROM roles WHERE id = $1")
                .bind(role_id.get())
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(
            (name, version, is_system),
            (original_name, original_version, true)
        );
    }

    #[sqlx::test(migrator = "crate::HISTORICAL_MIGRATOR")]
    async fn role_crud_patch_filters_and_cross_scope_404(pool: PgPool) {
        seed_fixtures(&pool).await;
        let (_catalog, roles) = services(pool.clone());
        let tenant_a = tenant_context(1, 10, 100).await;
        let tenant_b = tenant_context(2, 20, 101).await;

        let role_a = roles
            .create_for_tenant(
                &tenant_a,
                new_role("  ADMIN ", " Admin ", Some("  initial  ")),
                RequestId::now_v7(),
            )
            .await
            .unwrap();
        assert_eq!(role_a.code, "admin");
        assert_eq!(role_a.description.as_deref(), Some("initial"));
        assert_eq!(role_a.version, 1);
        assert_eq!(role_a.tenant_id, Some(tenant_a.tenant_id()));

        let role_b = roles
            .create_for_tenant(
                &tenant_b,
                new_role("admin", "Admin B", None),
                RequestId::now_v7(),
            )
            .await
            .unwrap();
        assert_ne!(role_a.id, role_b.id);
        assert_eq!(role_b.tenant_id, Some(tenant_b.tenant_id()));

        let platform_role = roles
            .create_platform(
                new_role("platform_ops", "Platform Ops", None),
                platform_actor(30),
            )
            .await
            .unwrap();
        assert!(platform_role.tenant_id.is_none());
        assert_eq!(
            roles.get_platform(platform_role.id).await.unwrap().id,
            platform_role.id
        );
        assert!(matches!(
            roles.get_for_tenant(&tenant_a, platform_role.id).await,
            Err(RoleError::NotFound)
        ));
        assert!(matches!(
            roles.get_platform(role_a.id).await,
            Err(RoleError::NotFound)
        ));
        assert!(matches!(
            roles.get_for_tenant(&tenant_b, role_a.id).await,
            Err(RoleError::NotFound)
        ));

        let (listed, pagination) = roles
            .list_for_tenant(
                &tenant_a,
                RoleFilter {
                    status: Some(RoleStatus::Active),
                    is_system: Some(false),
                    q: Some("ad".into()),
                },
                PageRequest {
                    page: 1,
                    page_size: 20,
                    sort: Some("-code".into()),
                },
            )
            .await
            .unwrap();
        assert_eq!(pagination.total, 1);
        assert_eq!(listed[0].id, role_a.id);
        let (platform_roles, platform_pagination) = roles
            .list_platform(
                RoleFilter::default(),
                PageRequest {
                    page: 1,
                    page_size: 20,
                    sort: Some("code".into()),
                },
            )
            .await
            .unwrap();
        assert_eq!(platform_pagination.total, 1);
        assert_eq!(platform_roles[0].id, platform_role.id);

        let updated = roles
            .update_for_tenant(
                &tenant_a,
                role_a.id,
                RoleChanges {
                    name: Some("Admin Updated".into()),
                    description: Some(Some("kept".into())),
                    status: Some(RoleStatus::Active),
                    version: 1,
                },
                RequestId::now_v7(),
            )
            .await
            .unwrap();
        assert_eq!(updated.version, 2);
        assert_eq!(updated.name, "Admin Updated");
        assert_eq!(updated.description.as_deref(), Some("kept"));

        let renamed = roles
            .update_for_tenant(
                &tenant_a,
                role_a.id,
                RoleChanges {
                    name: Some("Admin Renamed".into()),
                    description: None,
                    status: None,
                    version: 2,
                },
                RequestId::now_v7(),
            )
            .await
            .unwrap();
        assert_eq!(renamed.version, 3);
        assert_eq!(renamed.description.as_deref(), Some("kept"));

        let cleared = roles
            .update_for_tenant(
                &tenant_a,
                role_a.id,
                RoleChanges {
                    name: None,
                    description: Some(None),
                    status: Some(RoleStatus::Disabled),
                    version: 3,
                },
                RequestId::now_v7(),
            )
            .await
            .unwrap();
        assert_eq!(cleared.version, 4);
        assert!(cleared.description.is_none());
        assert_eq!(cleared.status, RoleStatus::Disabled);

        assert!(matches!(
            roles
                .update_for_tenant(
                    &tenant_a,
                    role_a.id,
                    RoleChanges {
                        name: Some("Stale".into()),
                        description: None,
                        status: None,
                        version: 3,
                    },
                    RequestId::now_v7(),
                )
                .await,
            Err(RoleError::VersionConflict)
        ));
        assert!(matches!(
            roles
                .update_for_tenant(
                    &tenant_a,
                    role_a.id,
                    RoleChanges {
                        name: Some("   ".into()),
                        description: None,
                        status: None,
                        version: 4,
                    },
                    RequestId::now_v7(),
                )
                .await,
            Err(RoleError::Validation(_))
        ));
        assert!(matches!(
            roles
                .update_for_tenant(
                    &tenant_b,
                    role_a.id,
                    RoleChanges {
                        name: Some("Other Tenant".into()),
                        description: None,
                        status: None,
                        version: 4,
                    },
                    RequestId::now_v7(),
                )
                .await,
            Err(RoleError::NotFound)
        ));
        let persisted = roles.get_for_tenant(&tenant_a, role_a.id).await.unwrap();
        assert_eq!(persisted.version, 4);
        assert_eq!(persisted.name, "Admin Renamed");

        let duplicate = roles
            .create_for_tenant(
                &tenant_a,
                new_role("ADMIN", "Duplicate", None),
                RequestId::now_v7(),
            )
            .await;
        assert!(matches!(duplicate, Err(RoleError::CodeConflict)));
        assert!(matches!(
            roles
                .delete_for_tenant(&tenant_b, role_a.id, 4, RequestId::now_v7())
                .await,
            Err(RoleError::NotFound)
        ));
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM roles WHERE code = 'admin'")
                .fetch_one(&pool)
                .await
                .unwrap(),
            2
        );
    }

    #[sqlx::test(migrator = "crate::HISTORICAL_MIGRATOR")]
    async fn concurrent_patch_and_delete_respect_versions(pool: PgPool) {
        seed_fixtures(&pool).await;
        let (_catalog, roles) = services(pool.clone());
        let tenant_a = tenant_context(1, 10, 100).await;
        let role = roles
            .create_for_tenant(
                &tenant_a,
                new_role("editor", "Editor", None),
                RequestId::now_v7(),
            )
            .await
            .unwrap();

        let first = roles.update_for_tenant(
            &tenant_a,
            role.id,
            RoleChanges {
                name: Some("Editor One".into()),
                description: None,
                status: None,
                version: 1,
            },
            RequestId::now_v7(),
        );
        let second = roles.update_for_tenant(
            &tenant_a,
            role.id,
            RoleChanges {
                name: Some("Editor Two".into()),
                description: None,
                status: None,
                version: 1,
            },
            RequestId::now_v7(),
        );
        let (first, second) = tokio::join!(first, second);
        let outcomes = [first, second];
        assert_eq!(outcomes.iter().filter(|outcome| outcome.is_ok()).count(), 1);
        assert_eq!(
            outcomes
                .iter()
                .filter(|outcome| matches!(outcome, Err(RoleError::VersionConflict)))
                .count(),
            1
        );
        let after_patch = roles.get_for_tenant(&tenant_a, role.id).await.unwrap();
        assert_eq!(after_patch.version, 2);
        let winner_name = outcomes.into_iter().find_map(Result::ok).unwrap().name;
        assert_eq!(after_patch.name, winner_name);

        let delete = roles.delete_for_tenant(&tenant_a, role.id, 2, RequestId::now_v7());
        let update = roles.update_for_tenant(
            &tenant_a,
            role.id,
            RoleChanges {
                name: Some("Editor Three".into()),
                description: None,
                status: None,
                version: 2,
            },
            RequestId::now_v7(),
        );
        let (deleted, updated) = tokio::join!(delete, update);
        match (deleted, updated) {
            (Ok(()), Err(RoleError::NotFound | RoleError::VersionConflict)) => {
                assert!(matches!(
                    roles.get_for_tenant(&tenant_a, role.id).await,
                    Err(RoleError::NotFound)
                ));
            }
            (Err(RoleError::VersionConflict), Ok(updated)) => {
                assert_eq!(updated.version, 3);
                assert_eq!(updated.name, "Editor Three");
            }
            other => panic!("unexpected concurrent delete/update outcome: {other:?}"),
        }
    }

    #[sqlx::test(migrator = "crate::HISTORICAL_MIGRATOR")]
    async fn system_roles_and_assigned_roles_are_protected_and_delete_cleans_relations(
        pool: PgPool,
    ) {
        seed_fixtures(&pool).await;
        let (catalog, roles) = services(pool.clone());
        catalog.sync().await.unwrap();
        roles.sync_system_roles().await.unwrap();
        let tenant_a = tenant_context(1, 10, 100).await;
        let tenant_b = tenant_context(2, 20, 101).await;

        let (system_roles, _) = roles
            .list_for_tenant(
                &tenant_a,
                RoleFilter {
                    is_system: Some(true),
                    ..RoleFilter::default()
                },
                PageRequest::default(),
            )
            .await
            .unwrap();
        let system_role = system_roles
            .into_iter()
            .find(|role| role.code == "tenant_admin")
            .unwrap();
        assert!(matches!(
            roles
                .update_for_tenant(
                    &tenant_a,
                    system_role.id,
                    RoleChanges {
                        name: Some("Tampered".into()),
                        description: None,
                        status: None,
                        version: system_role.version,
                    },
                    RequestId::now_v7(),
                )
                .await,
            Err(RoleError::SystemProtected)
        ));
        assert!(matches!(
            roles
                .delete_for_tenant(
                    &tenant_a,
                    system_role.id,
                    system_role.version,
                    RequestId::now_v7(),
                )
                .await,
            Err(RoleError::SystemProtected)
        ));
        assert_eq!(
            roles
                .get_for_tenant(&tenant_a, system_role.id)
                .await
                .unwrap()
                .name,
            system_role.name
        );

        let assigned = roles
            .create_for_tenant(
                &tenant_a,
                new_role("assigned", "Assigned", None),
                RequestId::now_v7(),
            )
            .await
            .unwrap();
        let permission = catalog
            .get_active_permission("iam:role:read")
            .await
            .unwrap();
        let mut connection = pool.acquire().await.unwrap();
        assert!(
            repository::insert_role_permission(
                &mut connection,
                SnowflakeId::try_from(9001).unwrap(),
                Some(tenant_a.tenant_id()),
                "tenant:1",
                assigned.id,
                permission.id,
                SnowflakeId::try_from(100).unwrap(),
                Utc::now(),
            )
            .await
            .unwrap()
        );
        assert!(
            repository::insert_member_role(
                &mut connection,
                SnowflakeId::try_from(9002).unwrap(),
                tenant_a.tenant_id(),
                "tenant:1",
                tenant_a.member_id(),
                assigned.id,
                tenant_a.identity().user_id(),
                Utc::now(),
            )
            .await
            .unwrap()
        );
        drop(connection);

        assert!(matches!(
            roles
                .delete_for_tenant(
                    &tenant_a,
                    assigned.id,
                    assigned.version,
                    RequestId::now_v7(),
                )
                .await,
            Err(RoleError::InUse)
        ));
        let mut connection = pool.acquire().await.unwrap();
        assert!(
            repository::delete_member_role(
                &mut connection,
                tenant_a.tenant_id(),
                tenant_a.member_id(),
                assigned.id,
            )
            .await
            .unwrap()
        );
        drop(connection);

        roles
            .delete_for_tenant(
                &tenant_a,
                assigned.id,
                assigned.version,
                RequestId::now_v7(),
            )
            .await
            .unwrap();
        assert!(matches!(
            roles.get_for_tenant(&tenant_a, assigned.id).await,
            Err(RoleError::NotFound)
        ));
        let remaining_relations: i64 =
            sqlx::query_scalar("SELECT count(*) FROM role_permissions WHERE role_id = $1")
                .bind(assigned.id.get())
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(remaining_relations, 0);
        assert!(matches!(
            roles
                .delete_for_tenant(
                    &tenant_b,
                    system_role.id,
                    system_role.version,
                    RequestId::now_v7(),
                )
                .await,
            Err(RoleError::NotFound)
        ));
    }

    #[sqlx::test(migrator = "crate::HISTORICAL_MIGRATOR")]
    async fn duplicate_create_persists_failure_audit_without_partial_business_row(pool: PgPool) {
        seed_fixtures(&pool).await;
        let (_catalog, roles) = services(pool.clone());
        let tenant_a = tenant_context(1, 10, 100).await;
        roles
            .create_for_tenant(
                &tenant_a,
                new_role("writer", "Writer", None),
                RequestId::now_v7(),
            )
            .await
            .unwrap();
        let request_id = RequestId::now_v7();
        let duplicate = roles
            .create_for_tenant(
                &tenant_a,
                new_role("WRITER", "Duplicate Writer", Some("secret sentinel")),
                request_id,
            )
            .await;
        assert!(matches!(duplicate, Err(RoleError::CodeConflict)));

        let (result, failure_reason, tenant_id, actor_type, actor_id, after): (
            String,
            Option<String>,
            Option<i64>,
            String,
            Option<i64>,
            Option<serde_json::Value>,
        ) = sqlx::query_as(
            "SELECT result, failure_reason, tenant_id, actor_type, actor_id, after_data \
             FROM audit_events WHERE request_id = $1 ORDER BY created_at DESC LIMIT 1",
        )
        .bind(request_id.as_uuid())
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(result, AuditResult::Failure.as_str());
        assert_eq!(failure_reason.as_deref(), Some("conflict"));
        assert_eq!(tenant_id, Some(1));
        assert_eq!(actor_type, "tenant");
        assert_eq!(actor_id, Some(10));
        assert_eq!(after, Some(json!({"status": "active"})));
        let serialized = serde_json::to_string(&after.unwrap()).unwrap();
        assert!(!serialized.contains("secret sentinel"));
        let success_count: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM audit_events WHERE request_id = $1 AND result = 'success'",
        )
        .bind(request_id.as_uuid())
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(success_count, 0);
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM roles WHERE domain = 'tenant:1'")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(count, 1);
    }

    #[sqlx::test(migrator = "crate::HISTORICAL_MIGRATOR")]
    async fn audit_failure_rolls_back_role_writes_and_persists_failure(pool: PgPool) {
        seed_fixtures(&pool).await;
        let (catalog, roles) = services(pool.clone());
        catalog.sync().await.unwrap();
        let tenant_a = tenant_context(1, 10, 100).await;
        sqlx::query(
            "CREATE FUNCTION reject_role_success_audit() RETURNS TRIGGER LANGUAGE plpgsql AS $$ \
             BEGIN \
                 IF NEW.result = 'success' AND NEW.action IN \
                    ('role.create', 'role.update', 'role.delete') THEN \
                     RAISE EXCEPTION 'audit blocked'; \
                 END IF; \
                 RETURN NEW; \
             END; $$",
        )
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "CREATE TRIGGER reject_role_success_audit_trigger \
             BEFORE INSERT ON audit_events FOR EACH ROW \
             EXECUTE FUNCTION reject_role_success_audit()",
        )
        .execute(&pool)
        .await
        .unwrap();

        let create_request = RequestId::now_v7();
        assert!(matches!(
            roles
                .create_for_tenant(
                    &tenant_a,
                    new_role("blocked", "Blocked", None),
                    create_request,
                )
                .await,
            Err(RoleError::Internal)
        ));
        let blocked_roles: i64 =
            sqlx::query_scalar("SELECT count(*) FROM roles WHERE code = 'blocked'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(blocked_roles, 0);
        let failed_create_audits: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM audit_events \
             WHERE request_id = $1 AND action = 'role.create' AND result = 'failure'",
        )
        .bind(create_request.as_uuid())
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(failed_create_audits, 1);

        sqlx::query("DROP TRIGGER reject_role_success_audit_trigger ON audit_events")
            .execute(&pool)
            .await
            .unwrap();
        let existing = roles
            .create_for_tenant(
                &tenant_a,
                new_role("rolled", "Rolled", None),
                RequestId::now_v7(),
            )
            .await
            .unwrap();
        let permission = catalog
            .get_active_permission("iam:role:read")
            .await
            .unwrap();
        let mut connection = pool.acquire().await.unwrap();
        repository::insert_role_permission(
            &mut connection,
            SnowflakeId::try_from(9101).unwrap(),
            Some(tenant_a.tenant_id()),
            "tenant:1",
            existing.id,
            permission.id,
            SnowflakeId::try_from(100).unwrap(),
            Utc::now(),
        )
        .await
        .unwrap();
        drop(connection);
        sqlx::query(
            "CREATE TRIGGER reject_role_success_audit_trigger \
             BEFORE INSERT ON audit_events FOR EACH ROW \
             EXECUTE FUNCTION reject_role_success_audit()",
        )
        .execute(&pool)
        .await
        .unwrap();

        let update_request = RequestId::now_v7();
        assert!(matches!(
            roles
                .update_for_tenant(
                    &tenant_a,
                    existing.id,
                    RoleChanges {
                        name: Some("Should Roll Back".into()),
                        description: None,
                        status: None,
                        version: 1,
                    },
                    update_request,
                )
                .await,
            Err(RoleError::Internal)
        ));
        let unchanged = roles.get_for_tenant(&tenant_a, existing.id).await.unwrap();
        assert_eq!(unchanged.name, "Rolled");
        assert_eq!(unchanged.version, 1);
        let failed_update_audits: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM audit_events \
             WHERE request_id = $1 AND action = 'role.update' AND result = 'failure'",
        )
        .bind(update_request.as_uuid())
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(failed_update_audits, 1);

        let delete_request = RequestId::now_v7();
        assert!(matches!(
            roles
                .delete_for_tenant(&tenant_a, existing.id, 1, delete_request)
                .await,
            Err(RoleError::Internal)
        ));
        assert!(roles.get_for_tenant(&tenant_a, existing.id).await.is_ok());
        let relation_count: i64 =
            sqlx::query_scalar("SELECT count(*) FROM role_permissions WHERE role_id = $1")
                .bind(existing.id.get())
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(relation_count, 1);
        let failed_delete_audits: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM audit_events \
             WHERE request_id = $1 AND action = 'role.delete' AND result = 'failure'",
        )
        .bind(delete_request.as_uuid())
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(failed_delete_audits, 1);
    }

    #[sqlx::test(migrator = "crate::HISTORICAL_MIGRATOR")]
    async fn role_permission_grant_revoke_is_idempotent_and_audited(pool: PgPool) {
        seed_fixtures(&pool).await;
        let (catalog, roles) = services(pool.clone());
        catalog.sync().await.unwrap();
        let tenant_a = tenant_context(1, 10, 100).await;
        let role = roles
            .create_for_tenant(
                &tenant_a,
                new_role("auditor", "Auditor", None),
                RequestId::now_v7(),
            )
            .await
            .unwrap();
        let permission = catalog
            .get_active_permission("iam:role:read")
            .await
            .unwrap();

        let granted = roles
            .grant_permission_for_tenant(&tenant_a, role.id, "iam:role:read", RequestId::now_v7())
            .await
            .unwrap();
        assert_eq!(granted.id, permission.id);
        roles
            .grant_permission_for_tenant(&tenant_a, role.id, "iam:role:read", RequestId::now_v7())
            .await
            .unwrap();
        let relation_count: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM role_permissions WHERE domain = 'tenant:1' AND role_id = $1",
        )
        .bind(role.id.get())
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(relation_count, 1);
        let grant_audits: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM audit_events \
             WHERE action = 'role.permission.grant' AND result = 'success' \
               AND tenant_id = 1 AND actor_type = 'tenant' AND actor_id = 10",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(grant_audits, 1);
        let (after_code, after_version): (Option<String>, Option<String>) = sqlx::query_as(
            "SELECT after_data ->> 'code', after_data ->> 'version' FROM audit_events \
             WHERE action = 'role.permission.grant' AND result = 'success'",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(after_code.as_deref(), Some("iam:role:read"));
        assert_eq!(after_version.as_deref(), Some("1"));

        let listed = roles
            .list_role_permissions_for_tenant(&tenant_a, role.id)
            .await
            .unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].code, "iam:role:read");

        roles
            .revoke_permission_for_tenant(&tenant_a, role.id, permission.id, RequestId::now_v7())
            .await
            .unwrap();
        roles
            .revoke_permission_for_tenant(&tenant_a, role.id, permission.id, RequestId::now_v7())
            .await
            .unwrap();
        let relation_count: i64 =
            sqlx::query_scalar("SELECT count(*) FROM role_permissions WHERE role_id = $1")
                .bind(role.id.get())
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(relation_count, 0);
        let revoke_audits: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM audit_events \
             WHERE action = 'role.permission.revoke' AND result = 'success' \
               AND tenant_id = 1 AND actor_type = 'tenant' AND actor_id = 10",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(revoke_audits, 1);
        let (before_code, before_version): (Option<String>, Option<String>) = sqlx::query_as(
            "SELECT before_data ->> 'code', before_data ->> 'version' FROM audit_events \
             WHERE action = 'role.permission.revoke' AND result = 'success'",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(before_code.as_deref(), Some("iam:role:read"));
        assert_eq!(before_version.as_deref(), Some("1"));
        assert!(
            roles
                .list_role_permissions_for_tenant(&tenant_a, role.id)
                .await
                .unwrap()
                .is_empty()
        );
    }

    #[sqlx::test(migrator = "crate::HISTORICAL_MIGRATOR")]
    async fn role_permission_grants_reject_cross_scope_disabled_unknown_and_system(pool: PgPool) {
        seed_fixtures(&pool).await;
        let (catalog, roles) = services(pool.clone());
        catalog.sync().await.unwrap();
        roles.sync_system_roles().await.unwrap();
        let tenant_a = tenant_context(1, 10, 100).await;
        let tenant_b = tenant_context(2, 20, 101).await;
        let tenant_role = roles
            .create_for_tenant(
                &tenant_a,
                new_role("operator", "Operator", None),
                RequestId::now_v7(),
            )
            .await
            .unwrap();
        let platform_role = roles
            .create_platform(
                new_role("platform_operator", "Platform Operator", None),
                platform_actor(30),
            )
            .await
            .unwrap();

        assert!(matches!(
            roles
                .grant_permission_for_tenant(
                    &tenant_a,
                    tenant_role.id,
                    "platform:tenant:update",
                    RequestId::now_v7(),
                )
                .await,
            Err(RoleError::PermissionNotAssignable)
        ));
        assert!(matches!(
            roles
                .grant_permission_for_tenant(
                    &tenant_a,
                    tenant_role.id,
                    "iam:role:missing",
                    RequestId::now_v7(),
                )
                .await,
            Err(RoleError::PermissionNotFound)
        ));
        sqlx::query("UPDATE permissions SET status = 'disabled' WHERE code = 'iam:role:read'")
            .execute(&pool)
            .await
            .unwrap();
        assert!(matches!(
            roles
                .grant_permission_for_tenant(
                    &tenant_a,
                    tenant_role.id,
                    "iam:role:read",
                    RequestId::now_v7(),
                )
                .await,
            Err(RoleError::PermissionNotFound)
        ));
        sqlx::query("UPDATE permissions SET status = 'active' WHERE code = 'iam:role:read'")
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("UPDATE resources SET status = 'disabled' WHERE code = 'iam:role'")
            .execute(&pool)
            .await
            .unwrap();
        assert!(matches!(
            roles
                .grant_permission_for_tenant(
                    &tenant_a,
                    tenant_role.id,
                    "iam:role:read",
                    RequestId::now_v7(),
                )
                .await,
            Err(RoleError::PermissionNotFound)
        ));
        sqlx::query("UPDATE resources SET status = 'active' WHERE code = 'iam:role'")
            .execute(&pool)
            .await
            .unwrap();
        assert!(matches!(
            roles
                .grant_permission_for_platform(
                    platform_role.id,
                    "iam:role:read",
                    platform_actor(30),
                )
                .await,
            Err(RoleError::PermissionNotAssignable)
        ));
        assert!(matches!(
            roles
                .grant_permission_for_tenant(
                    &tenant_b,
                    tenant_role.id,
                    "iam:role:read",
                    RequestId::now_v7(),
                )
                .await,
            Err(RoleError::NotFound)
        ));

        let (system_roles, _) = roles
            .list_for_tenant(
                &tenant_a,
                RoleFilter {
                    is_system: Some(true),
                    ..RoleFilter::default()
                },
                PageRequest::default(),
            )
            .await
            .unwrap();
        let system_role = system_roles
            .into_iter()
            .find(|role| role.code == "tenant_admin")
            .unwrap();
        let read_permission = catalog
            .get_active_permission("iam:role:read")
            .await
            .unwrap();
        assert!(matches!(
            roles
                .grant_permission_for_tenant(
                    &tenant_a,
                    system_role.id,
                    "iam:role:read",
                    RequestId::now_v7(),
                )
                .await,
            Err(RoleError::SystemProtected)
        ));
        assert!(matches!(
            roles
                .revoke_permission_for_tenant(
                    &tenant_a,
                    system_role.id,
                    read_permission.id,
                    RequestId::now_v7(),
                )
                .await,
            Err(RoleError::SystemProtected)
        ));
        assert!(matches!(
            roles
                .revoke_permission_for_tenant(
                    &tenant_a,
                    tenant_role.id,
                    SnowflakeId::try_from(9_999_999).unwrap(),
                    RequestId::now_v7(),
                )
                .await,
            Err(RoleError::PermissionNotFound)
        ));
        let custom_relations: i64 =
            sqlx::query_scalar("SELECT count(*) FROM role_permissions WHERE role_id = ANY($1)")
                .bind(vec![tenant_role.id.get(), platform_role.id.get()])
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(custom_relations, 0);
        let success_audits: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM audit_events \
             WHERE action IN ('role.permission.grant', 'role.permission.revoke') \
               AND result = 'success'",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(success_audits, 0);
    }

    #[sqlx::test(migrator = "crate::HISTORICAL_MIGRATOR")]
    async fn concurrent_permission_grants_converge_and_audit_failure_rolls_back(pool: PgPool) {
        seed_fixtures(&pool).await;
        let (catalog, roles) = services(pool.clone());
        catalog.sync().await.unwrap();
        let tenant_a = tenant_context(1, 10, 100).await;
        let role = roles
            .create_for_tenant(
                &tenant_a,
                new_role("concurrent", "Concurrent", None),
                RequestId::now_v7(),
            )
            .await
            .unwrap();
        let (first, second) = tokio::join!(
            roles.grant_permission_for_tenant(
                &tenant_a,
                role.id,
                "iam:role:read",
                RequestId::now_v7(),
            ),
            roles.grant_permission_for_tenant(
                &tenant_a,
                role.id,
                "iam:role:read",
                RequestId::now_v7(),
            )
        );
        first.unwrap();
        second.unwrap();
        let relation_count: i64 =
            sqlx::query_scalar("SELECT count(*) FROM role_permissions WHERE role_id = $1")
                .bind(role.id.get())
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(relation_count, 1);
        let grant_audits: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM audit_events \
             WHERE action = 'role.permission.grant' AND result = 'success'",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(grant_audits, 1);

        let permission = catalog
            .get_active_permission("iam:role:read")
            .await
            .unwrap();
        sqlx::query(
            "CREATE FUNCTION reject_role_permission_success_audit() \
             RETURNS TRIGGER LANGUAGE plpgsql AS $$ \
             BEGIN \
                 IF NEW.result = 'success' AND NEW.action IN \
                    ('role.permission.grant', 'role.permission.revoke') THEN \
                     RAISE EXCEPTION 'audit blocked'; \
                 END IF; \
                 RETURN NEW; \
             END; $$",
        )
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "CREATE TRIGGER reject_role_permission_success_audit_trigger \
             BEFORE INSERT ON audit_events FOR EACH ROW \
             EXECUTE FUNCTION reject_role_permission_success_audit()",
        )
        .execute(&pool)
        .await
        .unwrap();
        let blocked_role = roles
            .create_for_tenant(
                &tenant_a,
                new_role("blocked_permission", "Blocked Permission", None),
                RequestId::now_v7(),
            )
            .await
            .unwrap();
        let grant_request = RequestId::now_v7();
        assert!(matches!(
            roles
                .grant_permission_for_tenant(
                    &tenant_a,
                    blocked_role.id,
                    "iam:role:read",
                    grant_request,
                )
                .await,
            Err(RoleError::Internal)
        ));
        let blocked_relations: i64 =
            sqlx::query_scalar("SELECT count(*) FROM role_permissions WHERE role_id = $1")
                .bind(blocked_role.id.get())
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(blocked_relations, 0);
        let failed_grant_audits: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM audit_events \
             WHERE request_id = $1 AND action = 'role.permission.grant' \
               AND result = 'failure'",
        )
        .bind(grant_request.as_uuid())
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(failed_grant_audits, 1);
        let revoke_request = RequestId::now_v7();
        assert!(matches!(
            roles
                .revoke_permission_for_tenant(&tenant_a, role.id, permission.id, revoke_request,)
                .await,
            Err(RoleError::Internal)
        ));
        let preserved: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM role_permissions WHERE role_id = $1 AND permission_id = $2",
        )
        .bind(role.id.get())
        .bind(permission.id.get())
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(preserved, 1);
        let failed_revoke_audits: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM audit_events \
             WHERE request_id = $1 AND action = 'role.permission.revoke' \
               AND result = 'failure'",
        )
        .bind(revoke_request.as_uuid())
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(failed_revoke_audits, 1);
    }

    #[sqlx::test(migrator = "crate::HISTORICAL_MIGRATOR")]
    async fn member_role_assignments_are_idempotent_scoped_and_audited(pool: PgPool) {
        seed_fixtures(&pool).await;
        let (_catalog, roles) = services(pool.clone());
        let tenant_a = tenant_context(1, 10, 100).await;
        let tenant_b = tenant_context(2, 20, 101).await;
        let role_a = roles
            .create_for_tenant(
                &tenant_a,
                new_role("member_role_a", "Member Role A", None),
                RequestId::now_v7(),
            )
            .await
            .unwrap();
        let role_b = roles
            .create_for_tenant(
                &tenant_b,
                new_role("member_role_b", "Member Role B", None),
                RequestId::now_v7(),
            )
            .await
            .unwrap();
        roles
            .assign_member_role_for_tenant(
                &tenant_a,
                tenant_a.member_id(),
                role_a.id,
                RequestId::now_v7(),
            )
            .await
            .unwrap();
        roles
            .assign_member_role_for_tenant(
                &tenant_a,
                tenant_a.member_id(),
                role_a.id,
                RequestId::now_v7(),
            )
            .await
            .unwrap();
        let listed = roles
            .list_member_roles_for_tenant(&tenant_a, tenant_a.member_id())
            .await
            .unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id, role_a.id);
        let assign_audits: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM audit_events \
             WHERE action = 'role.assign' AND result = 'success' \
               AND tenant_id = 1 AND actor_type = 'tenant' AND actor_id = 10",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(assign_audits, 1);

        assert!(matches!(
            roles
                .assign_member_role_for_tenant(
                    &tenant_a,
                    tenant_a.member_id(),
                    role_b.id,
                    RequestId::now_v7(),
                )
                .await,
            Err(RoleError::NotFound)
        ));
        assert!(matches!(
            roles
                .assign_member_role_for_tenant(
                    &tenant_b,
                    tenant_b.member_id(),
                    role_a.id,
                    RequestId::now_v7(),
                )
                .await,
            Err(RoleError::NotFound)
        ));
        roles
            .unassign_member_role_for_tenant(
                &tenant_a,
                tenant_a.member_id(),
                role_a.id,
                RequestId::now_v7(),
            )
            .await
            .unwrap();
        roles
            .unassign_member_role_for_tenant(
                &tenant_a,
                tenant_a.member_id(),
                role_a.id,
                RequestId::now_v7(),
            )
            .await
            .unwrap();
        let unassign_audits: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM audit_events \
             WHERE action = 'role.unassign' AND result = 'success' AND tenant_id = 1",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(unassign_audits, 1);
        assert!(
            roles
                .list_member_roles_for_tenant(&tenant_a, tenant_a.member_id())
                .await
                .unwrap()
                .is_empty()
        );
    }

    #[sqlx::test(migrator = "crate::HISTORICAL_MIGRATOR")]
    async fn platform_user_assignment_is_idempotent_active_and_domain_scoped(pool: PgPool) {
        seed_fixtures(&pool).await;
        let (_catalog, roles) = services(pool.clone());
        let tenant_a = tenant_context(1, 10, 100).await;
        let platform_role = roles
            .create_platform(
                new_role("ops_reader", "Ops Reader", None),
                platform_actor(30),
            )
            .await
            .unwrap();
        let tenant_role = roles
            .create_for_tenant(
                &tenant_a,
                new_role("tenant_reader", "Tenant Reader", None),
                RequestId::now_v7(),
            )
            .await
            .unwrap();

        roles
            .assign_platform_user_role(sid(30), platform_role.id, platform_actor(30))
            .await
            .unwrap();
        roles
            .assign_platform_user_role(sid(30), platform_role.id, platform_actor(30))
            .await
            .unwrap();
        assert!(roles.has_active_platform_role(sid(30)).await.unwrap());
        assert_eq!(
            roles.list_platform_user_roles(sid(30)).await.unwrap().len(),
            1
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>(
                "SELECT count(*) FROM tenant_member_roles WHERE role_id = $1",
            )
            .bind(platform_role.id.get())
            .fetch_one(&pool)
            .await
            .unwrap(),
            0
        );
        let (actors, tenant_id, audits): (i64, Option<i64>, i64) = sqlx::query_as(
            "SELECT count(actor_id), max(tenant_id::bigint), count(*) FROM audit_events \
             WHERE action = 'role.assign' AND result = 'success' AND actor_type = 'platform'",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(actors, 1);
        assert_eq!(tenant_id, None);
        assert_eq!(audits, 1);

        assert!(matches!(
            roles
                .assign_platform_user_role(sid(30), tenant_role.id, platform_actor(30))
                .await,
            Err(RoleError::NotFound)
        ));
        sqlx::query("UPDATE users SET status = 'disabled' WHERE id = 20")
            .execute(&pool)
            .await
            .unwrap();
        assert!(matches!(
            roles
                .assign_platform_user_role(sid(20), platform_role.id, platform_actor(10))
                .await,
            Err(RoleError::AssignmentTargetInvalid)
        ));

        sqlx::query("UPDATE users SET status = 'disabled' WHERE id = 30")
            .execute(&pool)
            .await
            .unwrap();
        assert!(!roles.has_active_platform_role(sid(30)).await.unwrap());
        assert!(matches!(
            roles
                .assign_platform_user_role(sid(30), platform_role.id, platform_actor(10))
                .await,
            Err(RoleError::AssignmentTargetInvalid)
        ));
        assert_eq!(
            sqlx::query_scalar::<_, i64>(
                "SELECT count(*) FROM platform_user_roles WHERE user_id = 30 AND role_id = $1",
            )
            .bind(platform_role.id.get())
            .fetch_one(&pool)
            .await
            .unwrap(),
            1
        );

        roles
            .unassign_platform_user_role(sid(30), platform_role.id, platform_actor(10))
            .await
            .unwrap();
        roles
            .unassign_platform_user_role(sid(30), platform_role.id, platform_actor(10))
            .await
            .unwrap();
        assert_eq!(
            sqlx::query_scalar::<_, i64>(
                "SELECT count(*) FROM platform_user_roles WHERE user_id = 30",
            )
            .fetch_one(&pool)
            .await
            .unwrap(),
            0
        );
        let unassign_audits: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM audit_events \
             WHERE action = 'role.unassign' AND result = 'success' AND tenant_id IS NULL",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(unassign_audits, 1);
    }

    #[sqlx::test(migrator = "crate::HISTORICAL_MIGRATOR")]
    async fn concurrent_assignments_serialize_with_delete_and_inactive_members_are_ineffective(
        pool: PgPool,
    ) {
        seed_fixtures(&pool).await;
        let (_catalog, roles) = services(pool.clone());
        let tenant_a = tenant_context(1, 10, 100).await;
        let role = roles
            .create_for_tenant(
                &tenant_a,
                new_role("concurrent_member", "Concurrent Member", None),
                RequestId::now_v7(),
            )
            .await
            .unwrap();
        let (first, second) = tokio::join!(
            roles.assign_member_role_for_tenant(
                &tenant_a,
                tenant_a.member_id(),
                role.id,
                RequestId::now_v7(),
            ),
            roles.assign_member_role_for_tenant(
                &tenant_a,
                tenant_a.member_id(),
                role.id,
                RequestId::now_v7(),
            )
        );
        first.unwrap();
        second.unwrap();
        assert_eq!(
            sqlx::query_scalar::<_, i64>(
                "SELECT count(*) FROM tenant_member_roles WHERE role_id = $1",
            )
            .bind(role.id.get())
            .fetch_one(&pool)
            .await
            .unwrap(),
            1
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>(
                "SELECT count(*) FROM audit_events \
                 WHERE action = 'role.assign' AND result = 'success'",
            )
            .fetch_one(&pool)
            .await
            .unwrap(),
            1
        );

        let mut connection = pool.acquire().await.unwrap();
        assert_eq!(
            repository::active_role_ids_for_member(
                &mut connection,
                tenant_a.tenant_id(),
                tenant_a.member_id(),
            )
            .await
            .unwrap(),
            vec![role.id]
        );
        drop(connection);
        sqlx::query("UPDATE tenant_members SET status = 'disabled' WHERE id = 100")
            .execute(&pool)
            .await
            .unwrap();
        let mut connection = pool.acquire().await.unwrap();
        assert!(
            repository::active_role_ids_for_member(
                &mut connection,
                tenant_a.tenant_id(),
                tenant_a.member_id(),
            )
            .await
            .unwrap()
            .is_empty()
        );
        drop(connection);
        sqlx::query("UPDATE tenant_members SET status = 'removed' WHERE id = 100")
            .execute(&pool)
            .await
            .unwrap();
        let mut connection = pool.acquire().await.unwrap();
        assert!(
            repository::active_role_ids_for_member(
                &mut connection,
                tenant_a.tenant_id(),
                tenant_a.member_id(),
            )
            .await
            .unwrap()
            .is_empty()
        );
        drop(connection);
        assert_eq!(
            sqlx::query_scalar::<_, i64>(
                "SELECT count(*) FROM tenant_member_roles WHERE role_id = $1",
            )
            .bind(role.id.get())
            .fetch_one(&pool)
            .await
            .unwrap(),
            1
        );
        assert!(matches!(
            roles
                .assign_member_role_for_tenant(
                    &tenant_a,
                    tenant_a.member_id(),
                    role.id,
                    RequestId::now_v7(),
                )
                .await,
            Err(RoleError::AssignmentTargetInvalid)
        ));
        sqlx::query("UPDATE tenant_members SET status = 'active' WHERE id = 100")
            .execute(&pool)
            .await
            .unwrap();

        let race_role = roles
            .create_for_tenant(
                &tenant_a,
                new_role("delete_race", "Delete Race", None),
                RequestId::now_v7(),
            )
            .await
            .unwrap();
        let (assigned, deleted) = tokio::join!(
            roles.assign_member_role_for_tenant(
                &tenant_a,
                tenant_a.member_id(),
                race_role.id,
                RequestId::now_v7(),
            ),
            roles.delete_for_tenant(
                &tenant_a,
                race_role.id,
                race_role.version,
                RequestId::now_v7(),
            )
        );
        match (assigned, deleted) {
            (Ok(()), Err(RoleError::InUse)) => {
                assert_eq!(
                    sqlx::query_scalar::<_, i64>(
                        "SELECT count(*) FROM tenant_member_roles WHERE role_id = $1",
                    )
                    .bind(race_role.id.get())
                    .fetch_one(&pool)
                    .await
                    .unwrap(),
                    1
                );
            }
            (Err(RoleError::NotFound), Ok(())) => {
                assert_eq!(
                    sqlx::query_scalar::<_, i64>(
                        "SELECT count(*) FROM tenant_member_roles WHERE role_id = $1",
                    )
                    .bind(race_role.id.get())
                    .fetch_one(&pool)
                    .await
                    .unwrap(),
                    0
                );
            }
            other => panic!("unexpected assignment/delete race: {other:?}"),
        }
    }

    #[sqlx::test(migrator = "crate::HISTORICAL_MIGRATOR")]
    async fn assignment_audit_failure_rolls_back_relation(pool: PgPool) {
        seed_fixtures(&pool).await;
        let (_catalog, roles) = services(pool.clone());
        let tenant_a = tenant_context(1, 10, 100).await;
        let role = roles
            .create_for_tenant(
                &tenant_a,
                new_role("audit_assign", "Audit Assign", None),
                RequestId::now_v7(),
            )
            .await
            .unwrap();
        sqlx::query(
            "CREATE FUNCTION reject_assignment_success_audit() \
             RETURNS TRIGGER LANGUAGE plpgsql AS $$ \
             BEGIN \
                 IF NEW.result = 'success' AND NEW.action IN ('role.assign', 'role.unassign') THEN \
                     RAISE EXCEPTION 'audit blocked'; \
                 END IF; \
                 RETURN NEW; \
             END; $$",
        )
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "CREATE TRIGGER reject_assignment_success_audit_trigger \
             BEFORE INSERT ON audit_events FOR EACH ROW \
             EXECUTE FUNCTION reject_assignment_success_audit()",
        )
        .execute(&pool)
        .await
        .unwrap();
        let assign_request = RequestId::now_v7();
        assert!(matches!(
            roles
                .assign_member_role_for_tenant(
                    &tenant_a,
                    tenant_a.member_id(),
                    role.id,
                    assign_request,
                )
                .await,
            Err(RoleError::Internal)
        ));
        assert_eq!(
            sqlx::query_scalar::<_, i64>(
                "SELECT count(*) FROM tenant_member_roles WHERE role_id = $1",
            )
            .bind(role.id.get())
            .fetch_one(&pool)
            .await
            .unwrap(),
            0
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>(
                "SELECT count(*) FROM audit_events \
                 WHERE request_id = $1 AND action = 'role.assign' AND result = 'failure'",
            )
            .bind(assign_request.as_uuid())
            .fetch_one(&pool)
            .await
            .unwrap(),
            1
        );
        sqlx::query("DROP TRIGGER reject_assignment_success_audit_trigger ON audit_events")
            .execute(&pool)
            .await
            .unwrap();
        roles
            .assign_member_role_for_tenant(
                &tenant_a,
                tenant_a.member_id(),
                role.id,
                RequestId::now_v7(),
            )
            .await
            .unwrap();
        sqlx::query(
            "CREATE TRIGGER reject_assignment_success_audit_trigger \
             BEFORE INSERT ON audit_events FOR EACH ROW \
             EXECUTE FUNCTION reject_assignment_success_audit()",
        )
        .execute(&pool)
        .await
        .unwrap();
        let unassign_request = RequestId::now_v7();
        assert!(matches!(
            roles
                .unassign_member_role_for_tenant(
                    &tenant_a,
                    tenant_a.member_id(),
                    role.id,
                    unassign_request,
                )
                .await,
            Err(RoleError::Internal)
        ));
        assert_eq!(
            sqlx::query_scalar::<_, i64>(
                "SELECT count(*) FROM tenant_member_roles WHERE role_id = $1",
            )
            .bind(role.id.get())
            .fetch_one(&pool)
            .await
            .unwrap(),
            1
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>(
                "SELECT count(*) FROM audit_events \
                 WHERE request_id = $1 AND action = 'role.unassign' AND result = 'failure'",
            )
            .bind(unassign_request.as_uuid())
            .fetch_one(&pool)
            .await
            .unwrap(),
            1
        );
    }

    #[sqlx::test(migrator = "crate::HISTORICAL_MIGRATOR")]
    async fn authorization_audit_actions_whitelist_and_actor_attribution(pool: PgPool) {
        seed_fixtures(&pool).await;
        let (catalog, roles) = services(pool.clone());
        catalog.sync().await.unwrap();
        let tenant_a = tenant_context(1, 10, 100).await;
        let sentinel = "SENSITIVE_AUDIT_SENTINEL_7f2d1c";

        let tenant_role = roles
            .create_for_tenant(
                &tenant_a,
                new_role("audited_tenant", "Audited Tenant", Some(sentinel)),
                RequestId::now_v7(),
            )
            .await
            .unwrap();
        let tenant_role = roles
            .update_for_tenant(
                &tenant_a,
                tenant_role.id,
                RoleChanges {
                    name: Some("Audited Tenant Updated".into()),
                    description: Some(Some(format!("{sentinel}-updated"))),
                    status: None,
                    version: 1,
                },
                RequestId::now_v7(),
            )
            .await
            .unwrap();
        let read_permission = catalog
            .get_active_permission("iam:role:read")
            .await
            .unwrap();
        roles
            .grant_permission_for_tenant(
                &tenant_a,
                tenant_role.id,
                "iam:role:read",
                RequestId::now_v7(),
            )
            .await
            .unwrap();
        roles
            .revoke_permission_for_tenant(
                &tenant_a,
                tenant_role.id,
                read_permission.id,
                RequestId::now_v7(),
            )
            .await
            .unwrap();
        roles
            .assign_member_role_for_tenant(
                &tenant_a,
                tenant_a.member_id(),
                tenant_role.id,
                RequestId::now_v7(),
            )
            .await
            .unwrap();
        roles
            .unassign_member_role_for_tenant(
                &tenant_a,
                tenant_a.member_id(),
                tenant_role.id,
                RequestId::now_v7(),
            )
            .await
            .unwrap();
        let tenant_failure_request = RequestId::now_v7();
        assert!(matches!(
            roles
                .update_for_tenant(
                    &tenant_a,
                    tenant_role.id,
                    RoleChanges {
                        name: Some(sentinel.into()),
                        description: Some(Some(sentinel.repeat(20))),
                        status: None,
                        version: tenant_role.version,
                    },
                    tenant_failure_request,
                )
                .await,
            Err(RoleError::Validation(_))
        ));
        roles
            .delete_for_tenant(
                &tenant_a,
                tenant_role.id,
                tenant_role.version,
                RequestId::now_v7(),
            )
            .await
            .unwrap();

        let platform_role = roles
            .create_platform(
                new_role("audited_platform", "Audited Platform", Some(sentinel)),
                platform_actor(30),
            )
            .await
            .unwrap();
        let platform_read = catalog
            .get_active_permission("platform:role:read")
            .await
            .unwrap();
        roles
            .grant_permission_for_platform(
                platform_role.id,
                "platform:role:read",
                platform_actor(30),
            )
            .await
            .unwrap();
        roles
            .revoke_permission_for_platform(platform_role.id, platform_read.id, platform_actor(30))
            .await
            .unwrap();
        roles
            .assign_platform_user_role(sid(30), platform_role.id, platform_actor(30))
            .await
            .unwrap();
        roles
            .unassign_platform_user_role(sid(30), platform_role.id, platform_actor(30))
            .await
            .unwrap();
        roles
            .delete_platform(platform_role.id, platform_role.version, platform_actor(30))
            .await
            .unwrap();

        let tenant_success_actions: Vec<String> = sqlx::query_scalar(
            "SELECT action FROM audit_events \
             WHERE result = 'success' AND action LIKE 'role.%' \
               AND actor_type = 'tenant' AND tenant_id = 1 AND actor_id = 10 \
             ORDER BY action",
        )
        .fetch_all(&pool)
        .await
        .unwrap();
        assert_eq!(
            tenant_success_actions,
            vec![
                "role.assign",
                "role.create",
                "role.delete",
                "role.permission.grant",
                "role.permission.revoke",
                "role.unassign",
                "role.update",
            ]
        );
        let platform_success_actions: Vec<String> = sqlx::query_scalar(
            "SELECT action FROM audit_events \
             WHERE result = 'success' AND action LIKE 'role.%' \
               AND actor_type = 'platform' AND tenant_id IS NULL AND actor_id = 30 \
             ORDER BY action",
        )
        .fetch_all(&pool)
        .await
        .unwrap();
        assert_eq!(
            platform_success_actions,
            vec![
                "role.assign",
                "role.create",
                "role.delete",
                "role.permission.grant",
                "role.permission.revoke",
                "role.unassign",
            ]
        );
        let (failure_result, failure_reason, failure_tenant, failure_actor_type, failure_actor): (
            String,
            Option<String>,
            Option<i64>,
            String,
            Option<i64>,
        ) = sqlx::query_as(
            "SELECT result, failure_reason, tenant_id, actor_type, actor_id \
             FROM audit_events WHERE request_id = $1",
        )
        .bind(tenant_failure_request.as_uuid())
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(failure_result, "failure");
        assert_eq!(failure_reason.as_deref(), Some("validation"));
        assert_eq!(failure_tenant, Some(1));
        assert_eq!(failure_actor_type, "tenant");
        assert_eq!(failure_actor, Some(10));

        let sensitive_rows: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM audit_events \
             WHERE COALESCE(before_data::text, '') ILIKE '%sensitive_audit_sentinel%' \
                OR COALESCE(after_data::text, '') ILIKE '%sensitive_audit_sentinel%'",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!(sensitive_rows, 0);
        let payload_keys: Vec<String> = sqlx::query_scalar(
            "SELECT DISTINCT key FROM ( \
                 SELECT jsonb_object_keys(before_data) AS key FROM audit_events \
                 WHERE before_data IS NOT NULL \
                 UNION ALL \
                 SELECT jsonb_object_keys(after_data) AS key FROM audit_events \
                 WHERE after_data IS NOT NULL \
             ) keys ORDER BY key",
        )
        .fetch_all(&pool)
        .await
        .unwrap();
        assert_eq!(
            payload_keys,
            vec!["code", "name", "status", "version"]
                .into_iter()
                .map(str::to_owned)
                .collect::<Vec<_>>()
        );
    }
}
