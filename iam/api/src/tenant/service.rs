use super::{
    domain::{NewTenant, Tenant, TenantChanges, TenantFilter, TenantStatus},
    error::TenantError,
    repository,
};
use crate::{ActorType, AuditActor, AuditEvent, AuditResult, AuditService};
use chrono::Utc;
use iam_database::{PgConnection, PgPool};
use iam_http::{PageRequest, Pagination};
use iam_http::{SnowflakeGenerator, SnowflakeId};
use serde_json::json;
use std::sync::Arc;

const MAX_PAGE_OFFSET: u64 = 100_000;
const TENANT_SORT_COLUMNS: &[&str] = &["code", "name", "status", "created_at", "updated_at", "id"];

#[derive(Clone)]
pub struct TenantService {
    pool: PgPool,
    ids: Arc<SnowflakeGenerator>,
    audit: AuditService,
}

impl TenantService {
    pub fn new(pool: PgPool, ids: Arc<SnowflakeGenerator>, audit: AuditService) -> Self {
        Self { pool, ids, audit }
    }

    pub async fn create(&self, input: NewTenant, actor: AuditActor) -> Result<Tenant, TenantError> {
        let input = match input.normalized() {
            Ok(input) => input,
            Err(issue) => {
                let error = TenantError::from(issue);
                self.record_failure(
                    actor,
                    "tenant.create",
                    None,
                    None,
                    Some(TenantStatus::Active.as_str()),
                    &error,
                )
                .await;
                return Err(error);
            }
        };
        let tenant_id = self.next_id()?;
        let audit_id = self.next_id()?;
        let now = Utc::now();
        let mut tx = self.pool.begin().await.map_err(|error| {
            crate::error::sql_error("tenant.begin", error);
            TenantError::Internal
        })?;
        let tenant = match repository::insert(
            &mut tx,
            tenant_id,
            &input.code,
            &input.name,
            TenantStatus::Active,
            now,
        )
        .await
        {
            Ok(tenant) => tenant,
            Err(error) => {
                let _ = tx.rollback().await;
                let error = TenantError::from(error);
                self.record_failure(
                    actor,
                    "tenant.create",
                    None,
                    None,
                    Some(TenantStatus::Active.as_str()),
                    &error,
                )
                .await;
                return Err(error);
            }
        };
        let event = AuditEvent {
            id: audit_id,
            request_id: actor.request_id,
            tenant_id: Some(tenant.id),
            actor_type: ActorType::Platform,
            actor_id: Some(actor.actor_id),
            action: "tenant.create".into(),
            resource_type: "tenant".into(),
            resource_id: Some(tenant.id),
            before_data: None,
            after_data: Some(json!({"status": tenant.status.as_str()})),
            result: AuditResult::Success,
            failure_reason: None,
            created_at: now,
        };
        if self.audit.record_success(&mut tx, &event).await.is_err() {
            let _ = tx.rollback().await;
            crate::error::internal("tenant.service");
            let error = TenantError::Internal;
            self.record_failure(
                actor,
                "tenant.create",
                Some(tenant.id),
                None,
                Some(tenant.status.as_str()),
                &error,
            )
            .await;
            return Err(error);
        }
        if let Err(error) = tx.commit().await {
            crate::error::sql_error("tenant.commit", error);
            crate::error::internal("tenant.service");
            let error = TenantError::Internal;
            self.record_failure(
                actor,
                "tenant.create",
                Some(tenant.id),
                None,
                Some(tenant.status.as_str()),
                &error,
            )
            .await;
            return Err(error);
        }
        Ok(tenant)
    }

    pub async fn get(&self, id: SnowflakeId) -> Result<Tenant, TenantError> {
        let mut connection = self.pool.acquire().await.map_err(|error| {
            crate::error::sql_error("tenant.acquire", error);
            TenantError::Internal
        })?;
        repository::find_by_id(&mut connection, id)
            .await?
            .ok_or(TenantError::NotFound)
    }

    pub async fn list(
        &self,
        filter: TenantFilter,
        page: PageRequest,
    ) -> Result<(Vec<Tenant>, Pagination), TenantError> {
        let offset = page
            .offset(MAX_PAGE_OFFSET)
            .map_err(TenantError::from_pagination)?;
        let sort = page
            .sort_columns(TENANT_SORT_COLUMNS)
            .map_err(TenantError::from_pagination)?;
        let mut tx = self.pool.begin().await.map_err(|error| {
            crate::error::sql_error("tenant.begin", error);
            TenantError::Internal
        })?;
        let total = repository::count(&mut tx, filter).await?;
        let tenants = repository::page(
            &mut tx,
            filter,
            &sort,
            i64::from(page.page_size),
            i64::try_from(offset).map_err(|_| {
                crate::error::internal("tenant.service");
                TenantError::Internal
            })?,
        )
        .await?;
        tx.commit().await.map_err(|error| {
            crate::error::sql_error("tenant.commit", error);
            TenantError::Internal
        })?;
        Ok((tenants, page.pagination(total)))
    }

    pub async fn update(
        &self,
        id: SnowflakeId,
        changes: TenantChanges,
        actor: AuditActor,
    ) -> Result<Tenant, TenantError> {
        let requested_status = changes.status.map(TenantStatus::as_str);
        let changes = match changes.normalized() {
            Ok(changes) => changes,
            Err(issue) => {
                let error = TenantError::from(issue);
                self.record_failure(
                    actor,
                    "tenant.update",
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
        let mut tx = self.pool.begin().await.map_err(|error| {
            crate::error::sql_error("tenant.begin", error);
            TenantError::Internal
        })?;
        let mut tenant = match repository::lock_by_id(&mut tx, id).await {
            Ok(Some(tenant)) => tenant,
            Ok(None) => {
                let _ = tx.rollback().await;
                let error = TenantError::NotFound;
                self.record_failure(
                    actor,
                    "tenant.update",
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
                let error = TenantError::from(error);
                self.record_failure(
                    actor,
                    "tenant.update",
                    Some(id),
                    None,
                    requested_status,
                    &error,
                )
                .await;
                return Err(error);
            }
        };
        let before_status = tenant.status.as_str();
        tenant.apply_changes(&changes);
        let after_status = tenant.status.as_str();
        let now = Utc::now();
        let updated = match repository::update(&mut tx, id, &tenant.name, tenant.status, now).await
        {
            Ok(Some(updated)) => updated,
            Ok(None) => {
                let _ = tx.rollback().await;
                let error = TenantError::NotFound;
                self.record_failure(
                    actor,
                    "tenant.update",
                    Some(id),
                    Some(before_status),
                    Some(after_status),
                    &error,
                )
                .await;
                return Err(error);
            }
            Err(error) => {
                let _ = tx.rollback().await;
                let error = TenantError::from(error);
                self.record_failure(
                    actor,
                    "tenant.update",
                    Some(id),
                    Some(before_status),
                    Some(after_status),
                    &error,
                )
                .await;
                return Err(error);
            }
        };
        let event = AuditEvent {
            id: audit_id,
            request_id: actor.request_id,
            tenant_id: Some(updated.id),
            actor_type: ActorType::Platform,
            actor_id: Some(actor.actor_id),
            action: "tenant.update".into(),
            resource_type: "tenant".into(),
            resource_id: Some(updated.id),
            before_data: Some(json!({"status": before_status})),
            after_data: Some(json!({"status": after_status})),
            result: AuditResult::Success,
            failure_reason: None,
            created_at: now,
        };
        if self.audit.record_success(&mut tx, &event).await.is_err() {
            let _ = tx.rollback().await;
            crate::error::internal("tenant.service");
            let error = TenantError::Internal;
            self.record_failure(
                actor,
                "tenant.update",
                Some(id),
                Some(before_status),
                Some(after_status),
                &error,
            )
            .await;
            return Err(error);
        }
        if let Err(error) = tx.commit().await {
            crate::error::sql_error("tenant.commit", error);
            crate::error::internal("tenant.service");
            let error = TenantError::Internal;
            self.record_failure(
                actor,
                "tenant.update",
                Some(id),
                Some(before_status),
                Some(after_status),
                &error,
            )
            .await;
            return Err(error);
        }
        Ok(updated)
    }

    pub async fn lock_existing(
        &self,
        connection: &mut PgConnection,
        id: SnowflakeId,
    ) -> Result<Tenant, TenantError> {
        repository::lock_by_id(connection, id)
            .await?
            .ok_or(TenantError::NotFound)
    }

    pub async fn list_ids_in_tx(
        &self,
        connection: &mut PgConnection,
    ) -> Result<Vec<SnowflakeId>, TenantError> {
        repository::list_ids(connection).await.map_err(Into::into)
    }

    fn next_id(&self) -> Result<SnowflakeId, TenantError> {
        self.ids.next_id().map_err(|_| {
            crate::error::internal("tenant.service");
            TenantError::Internal
        })
    }

    #[allow(clippy::too_many_arguments)]
    async fn record_failure(
        &self,
        actor: AuditActor,
        action: &'static str,
        resource_id: Option<SnowflakeId>,
        before_status: Option<&'static str>,
        after_status: Option<&'static str>,
        error: &TenantError,
    ) {
        let Ok(id) = self.ids.next_id() else {
            return;
        };
        let event = AuditEvent {
            id,
            request_id: actor.request_id,
            tenant_id: resource_id,
            actor_type: ActorType::Platform,
            actor_id: Some(actor.actor_id),
            action: action.into(),
            resource_type: "tenant".into(),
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
