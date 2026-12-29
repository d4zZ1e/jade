use super::{
    catalog::{PERMISSION_DEFINITIONS, validate_definitions},
    domain::{Permission, PermissionFilter, Resource, ResourceFilter, ResourceScope},
    error::ResourceError,
    repository,
};
use crate::{ActorType, AuditEvent, AuditResult, AuditService};
use chrono::Utc;
use iam_database::{PgConnection, PgPool};
use iam_http::{PageRequest, Pagination};
use iam_http::{RequestId, SnowflakeGenerator, SnowflakeId};
use serde_json::json;
use std::sync::Arc;

const CATALOG_SYNC_LOCK: i64 = 0x4341_5441_4c4f_4701;
const MAX_PAGE_OFFSET: u64 = 100_000;
const RESOURCE_SORT_COLUMNS: &[&str] = &[
    "code",
    "name",
    "scope",
    "status",
    "created_at",
    "updated_at",
    "id",
];
const PERMISSION_SORT_COLUMNS: &[&str] = &[
    "code",
    "resource_code",
    "action",
    "scope",
    "status",
    "created_at",
    "updated_at",
    "id",
];

#[derive(Clone)]
pub struct CatalogService {
    pool: PgPool,
    ids: Arc<SnowflakeGenerator>,
    audit: AuditService,
}

impl CatalogService {
    pub fn new(pool: PgPool, ids: Arc<SnowflakeGenerator>, audit: AuditService) -> Self {
        Self { pool, ids, audit }
    }

    pub async fn sync(&self) -> Result<(), ResourceError> {
        validate_definitions(PERMISSION_DEFINITIONS)?;
        let mut tx = self.pool.begin().await.map_err(|error| {
            crate::error::sql_error("resource.begin", error);
            ResourceError::Internal
        })?;
        let result = self.sync_in_transaction(&mut tx).await;
        match result {
            Ok(()) => tx.commit().await.map_err(|error| {
                crate::error::sql_error("resource.commit", error);
                ResourceError::Internal
            }),
            Err(error) => {
                let _ = tx.rollback().await;
                Err(error)
            }
        }
    }

    pub async fn list_resources(
        &self,
        filter: ResourceFilter,
        page: PageRequest,
    ) -> Result<(Vec<Resource>, Pagination), ResourceError> {
        let offset = page
            .offset(MAX_PAGE_OFFSET)
            .map_err(ResourceError::from_pagination)?;
        let sort = page
            .sort_columns(RESOURCE_SORT_COLUMNS)
            .map_err(ResourceError::from_pagination)?;
        let mut tx = self.pool.begin().await.map_err(|error| {
            crate::error::sql_error("resource.begin", error);
            ResourceError::Internal
        })?;
        let total = repository::count_resources(&mut tx, &filter).await?;
        let resources = repository::page_resources(
            &mut tx,
            &filter,
            &sort,
            i64::from(page.page_size),
            i64::try_from(offset).map_err(|_| {
                crate::error::internal("resource.service");
                ResourceError::Internal
            })?,
        )
        .await?;
        tx.commit().await.map_err(|error| {
            crate::error::sql_error("resource.commit", error);
            ResourceError::Internal
        })?;
        Ok((resources, page.pagination(total)))
    }

    pub async fn list_permissions(
        &self,
        filter: PermissionFilter,
        page: PageRequest,
    ) -> Result<(Vec<Permission>, Pagination), ResourceError> {
        let offset = page
            .offset(MAX_PAGE_OFFSET)
            .map_err(ResourceError::from_pagination)?;
        let sort = page
            .sort_columns(PERMISSION_SORT_COLUMNS)
            .map_err(ResourceError::from_pagination)?;
        let sort = permission_sort_columns(&sort);
        let mut tx = self.pool.begin().await.map_err(|error| {
            crate::error::sql_error("resource.begin", error);
            ResourceError::Internal
        })?;
        let total = repository::count_permissions(&mut tx, &filter).await?;
        let permissions = repository::page_permissions(
            &mut tx,
            &filter,
            &sort,
            i64::from(page.page_size),
            i64::try_from(offset).map_err(|_| {
                crate::error::internal("resource.service");
                ResourceError::Internal
            })?,
        )
        .await?;
        tx.commit().await.map_err(|error| {
            crate::error::sql_error("resource.commit", error);
            ResourceError::Internal
        })?;
        Ok((permissions, page.pagination(total)))
    }

    pub async fn get_active_permission(&self, code: &str) -> Result<Permission, ResourceError> {
        let mut connection = self.pool.acquire().await.map_err(|error| {
            crate::error::sql_error("resource.acquire", error);
            ResourceError::Internal
        })?;
        repository::find_active_permission_by_code(&mut connection, code)
            .await?
            .ok_or(ResourceError::PermissionNotFound)
    }

    pub async fn find_permission_in_tx(
        &self,
        connection: &mut PgConnection,
        code: &str,
    ) -> Result<Option<Permission>, ResourceError> {
        repository::find_permission_by_code(connection, code)
            .await
            .map_err(Into::into)
    }

    pub async fn find_permission_by_id_in_tx(
        &self,
        connection: &mut PgConnection,
        id: SnowflakeId,
    ) -> Result<Option<Permission>, ResourceError> {
        repository::find_permission_by_id(connection, id)
            .await
            .map_err(Into::into)
    }

    pub async fn find_active_permission_in_tx(
        &self,
        connection: &mut PgConnection,
        code: &str,
    ) -> Result<Option<Permission>, ResourceError> {
        repository::find_active_permission_by_code(connection, code)
            .await
            .map_err(Into::into)
    }

    pub async fn find_active_permission_by_id_in_tx(
        &self,
        connection: &mut PgConnection,
        id: SnowflakeId,
    ) -> Result<Option<Permission>, ResourceError> {
        repository::find_active_permission_by_id(connection, id)
            .await
            .map_err(Into::into)
    }

    pub async fn list_active_permissions_in_tx(
        &self,
        connection: &mut PgConnection,
        scope: ResourceScope,
    ) -> Result<Vec<Permission>, ResourceError> {
        repository::list_active_permissions_by_scope(connection, scope)
            .await
            .map_err(Into::into)
    }

    async fn sync_in_transaction(
        &self,
        connection: &mut PgConnection,
    ) -> Result<(), ResourceError> {
        sqlx::query("SELECT pg_advisory_xact_lock($1)")
            .bind(CATALOG_SYNC_LOCK)
            .execute(&mut *connection)
            .await
            .map_err(|_| {
                crate::error::internal("resource.service");
                ResourceError::Internal
            })?;
        let now = Utc::now();
        let mut keep_resources = Vec::new();
        let mut keep_permissions = Vec::with_capacity(PERMISSION_DEFINITIONS.len());
        let mut index = 0;

        while index < PERMISSION_DEFINITIONS.len() {
            let first = PERMISSION_DEFINITIONS[index];
            keep_resources.push(first.resource_code.to_owned());
            let resource_id = self.next_id()?;
            let outcome = repository::upsert_resource(
                connection,
                resource_id,
                first.resource_code,
                first.resource_name,
                first.scope,
                Some(first.resource_description),
                now,
            )
            .await?;
            let resource_id = outcome.value.id;
            if outcome.changed {
                self.record_resource_change(connection, &outcome.value, now)
                    .await?;
            }

            let mut end = index;
            while end < PERMISSION_DEFINITIONS.len()
                && PERMISSION_DEFINITIONS[end].resource_code == first.resource_code
            {
                let definition = PERMISSION_DEFINITIONS[end];
                let code = definition.code()?;
                let permission_id = self.next_id()?;
                let outcome = repository::upsert_permission(
                    connection,
                    permission_id,
                    resource_id,
                    definition.action,
                    &code,
                    None,
                    now,
                )
                .await?;
                if outcome.changed {
                    self.record_permission_change(connection, &outcome.value, now)
                        .await?;
                }
                keep_permissions.push(code);
                end += 1;
            }
            index = end;
        }

        for resource in
            repository::disable_missing_resources(connection, &keep_resources, now).await?
        {
            self.record_resource_change(connection, &resource, now)
                .await?;
        }
        for permission in
            repository::disable_missing_permissions(connection, &keep_permissions, now).await?
        {
            self.record_permission_change(connection, &permission, now)
                .await?;
        }
        Ok(())
    }

    async fn record_resource_change(
        &self,
        connection: &mut PgConnection,
        resource: &Resource,
        now: chrono::DateTime<Utc>,
    ) -> Result<(), ResourceError> {
        let event = AuditEvent {
            id: self.next_id()?,
            request_id: RequestId::now_v7(),
            tenant_id: None,
            actor_type: ActorType::System,
            actor_id: None,
            action: "catalog.resource.sync".into(),
            resource_type: "resource".into(),
            resource_id: Some(resource.id),
            before_data: None,
            after_data: Some(json!({
                "code": resource.code,
                "name": resource.name,
                "status": resource.status.as_str(),
            })),
            result: AuditResult::Success,
            failure_reason: None,
            created_at: now,
        };
        self.audit
            .record_success(connection, &event)
            .await
            .map_err(|_| {
                crate::error::internal("resource.service");
                ResourceError::Internal
            })
    }

    async fn record_permission_change(
        &self,
        connection: &mut PgConnection,
        permission: &Permission,
        now: chrono::DateTime<Utc>,
    ) -> Result<(), ResourceError> {
        let event = AuditEvent {
            id: self.next_id()?,
            request_id: RequestId::now_v7(),
            tenant_id: None,
            actor_type: ActorType::System,
            actor_id: None,
            action: "catalog.permission.sync".into(),
            resource_type: "permission".into(),
            resource_id: Some(permission.id),
            before_data: None,
            after_data: Some(json!({
                "code": permission.code,
                "status": permission.status.as_str(),
            })),
            result: AuditResult::Success,
            failure_reason: None,
            created_at: now,
        };
        self.audit
            .record_success(connection, &event)
            .await
            .map_err(|_| {
                crate::error::internal("resource.service");
                ResourceError::Internal
            })
    }

    fn next_id(&self) -> Result<SnowflakeId, ResourceError> {
        self.ids.next_id().map_err(|_| {
            crate::error::internal("resource.service");
            ResourceError::Internal
        })
    }
}

fn permission_sort_columns(sort: &[(&'static str, bool)]) -> Vec<(&'static str, bool)> {
    sort.iter()
        .map(|(column, descending)| {
            let column = match *column {
                "code" => "p.code",
                "resource_code" => "r.code",
                "action" => "p.action",
                "scope" => "r.scope",
                "status" => "p.status",
                "created_at" => "p.created_at",
                "updated_at" => "p.updated_at",
                "id" => "p.id",
                _ => "p.id",
            };
            (column, *descending)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::resource::domain::{PermissionStatus, ResourceStatus};
    use iam_database::PgPool;
    use std::collections::BTreeSet;

    fn service(pool: PgPool) -> CatalogService {
        let ids = Arc::new(SnowflakeGenerator::new(40).unwrap());
        let audit = AuditService::new(pool.clone());
        CatalogService::new(pool, ids, audit)
    }

    async fn audit_count(pool: &PgPool) -> i64 {
        sqlx::query_scalar("SELECT count(*) FROM audit_events")
            .fetch_one(pool)
            .await
            .unwrap()
    }

    #[sqlx::test(migrator = "crate::HISTORICAL_MIGRATOR")]
    async fn sync_preserves_ids_updates_status_and_disables_removed_definitions(pool: PgPool) {
        sqlx::query(
            "INSERT INTO resources (id, code, name, scope, status, description) VALUES \
             (9001, 'iam:role', 'Old Role', 'tenant', 'disabled', 'old resource'), \
             (9101, 'legacy:item', 'Legacy Item', 'tenant', 'active', 'retired resource')",
        )
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO permissions (id, resource_id, action, code, status, description) VALUES \
             (9002, 9001, 'read', 'iam:role:read', 'disabled', 'old permission'), \
             (9102, 9101, 'read', 'legacy:item:read', 'active', 'retired permission')",
        )
        .execute(&pool)
        .await
        .unwrap();

        let catalog = service(pool.clone());
        catalog.sync().await.unwrap();

        let resource_count = PERMISSION_DEFINITIONS
            .iter()
            .map(|definition| definition.resource_code)
            .collect::<BTreeSet<_>>()
            .len();
        let expected_audits = resource_count + 1 + PERMISSION_DEFINITIONS.len() + 1;
        assert_eq!(audit_count(&pool).await, expected_audits as i64);

        let (resource_id, status, description): (i64, String, Option<String>) =
            sqlx::query_as("SELECT id, status, description FROM resources WHERE code = 'iam:role'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(resource_id, 9001);
        assert_eq!(status, "active");
        assert_eq!(
            description.as_deref(),
            Some("Tenant role definitions and member role assignment.")
        );

        let active = catalog
            .get_active_permission("iam:role:read")
            .await
            .unwrap();
        assert_eq!(active.id, "9002".parse().unwrap());
        assert_eq!(active.scope, ResourceScope::Tenant);
        assert!(matches!(
            catalog.get_active_permission("legacy:item:read").await,
            Err(ResourceError::PermissionNotFound)
        ));
        let resource_status: String =
            sqlx::query_scalar("SELECT status FROM resources WHERE code = 'legacy:item'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(resource_status, "disabled");
        let permission_status: String =
            sqlx::query_scalar("SELECT status FROM permissions WHERE code = 'legacy:item:read'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(permission_status, "disabled");

        catalog.sync().await.unwrap();
        assert_eq!(audit_count(&pool).await, expected_audits as i64);
        let (resources, _): (i64, i64) =
            sqlx::query_as("SELECT count(*), count(DISTINCT code) FROM resources")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(resources, (resource_count + 1) as i64);

        let mut tx = pool.begin().await.unwrap();
        assert_eq!(
            catalog
                .find_active_permission_in_tx(&mut tx, "iam:role:read")
                .await
                .unwrap()
                .unwrap()
                .id,
            "9002".parse().unwrap()
        );
        assert_eq!(
            catalog
                .list_active_permissions_in_tx(&mut tx, ResourceScope::Tenant)
                .await
                .unwrap()
                .len(),
            10
        );
        tx.rollback().await.unwrap();
    }

    #[sqlx::test(migrator = "crate::HISTORICAL_MIGRATOR")]
    async fn scope_conflict_rolls_back_all_catalog_changes(pool: PgPool) {
        sqlx::query(
            "INSERT INTO resources (id, code, name, scope, status) \
             VALUES (9201, 'iam:role', 'Wrong Scope', 'platform', 'active')",
        )
        .execute(&pool)
        .await
        .unwrap();
        let catalog = service(pool.clone());

        assert!(matches!(
            catalog.sync().await,
            Err(ResourceError::ScopeConflict)
        ));
        let (resources, permissions, audits): (i64, i64, i64) = sqlx::query_as(
            "SELECT \
             (SELECT count(*) FROM resources), \
             (SELECT count(*) FROM permissions), \
             (SELECT count(*) FROM audit_events)",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert_eq!((resources, permissions, audits), (1, 0, 0));
        let scope: String =
            sqlx::query_scalar("SELECT scope FROM resources WHERE code = 'iam:role'")
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(scope, "platform");
    }

    #[sqlx::test(migrator = "crate::HISTORICAL_MIGRATOR")]
    async fn concurrent_syncs_serialize_and_converge_to_one_catalog(pool: PgPool) {
        let catalog = service(pool.clone());
        let (first, second) = tokio::join!(catalog.sync(), catalog.sync());
        first.unwrap();
        second.unwrap();

        let (resources, distinct_resources, permissions, distinct_permissions, audits): (
            i64,
            i64,
            i64,
            i64,
            i64,
        ) = sqlx::query_as(
            "SELECT \
             (SELECT count(*) FROM resources), \
             (SELECT count(DISTINCT code) FROM resources), \
             (SELECT count(*) FROM permissions), \
             (SELECT count(DISTINCT code) FROM permissions), \
             (SELECT count(*) FROM audit_events)",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        let resource_count = PERMISSION_DEFINITIONS
            .iter()
            .map(|definition| definition.resource_code)
            .collect::<BTreeSet<_>>()
            .len() as i64;
        assert_eq!(resources, resource_count);
        assert_eq!(distinct_resources, resource_count);
        assert_eq!(permissions, PERMISSION_DEFINITIONS.len() as i64);
        assert_eq!(distinct_permissions, PERMISSION_DEFINITIONS.len() as i64);
        assert_eq!(audits, resource_count + PERMISSION_DEFINITIONS.len() as i64);
    }

    #[sqlx::test(migrator = "crate::HISTORICAL_MIGRATOR")]
    async fn listing_filters_and_pagination_bound_sql_queries(pool: PgPool) {
        let catalog = service(pool.clone());
        catalog.sync().await.unwrap();

        let (resources, pagination) = catalog
            .list_resources(
                ResourceFilter {
                    scope: Some(ResourceScope::Platform),
                    status: Some(ResourceStatus::Active),
                    q: Some("tenant".into()),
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
        assert_eq!(resources[0].code, "platform:tenant");

        let (permissions, pagination) = catalog
            .list_permissions(
                PermissionFilter {
                    scope: Some(ResourceScope::Tenant),
                    status: Some(PermissionStatus::Active),
                    resource_code: Some("iam:role".into()),
                    q: Some("read".into()),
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
        assert_eq!(permissions[0].code, "iam:role:read");

        let mut tx = pool.begin().await.unwrap();
        assert_eq!(
            catalog
                .find_permission_in_tx(&mut tx, "iam:role:read")
                .await
                .unwrap()
                .unwrap()
                .code,
            "iam:role:read"
        );
        let permission_id = permissions[0].id;
        assert_eq!(
            catalog
                .find_permission_by_id_in_tx(&mut tx, permission_id)
                .await
                .unwrap()
                .unwrap()
                .id,
            permission_id
        );
        assert_eq!(
            catalog
                .find_active_permission_by_id_in_tx(&mut tx, permission_id)
                .await
                .unwrap()
                .unwrap()
                .id,
            permission_id
        );
        tx.rollback().await.unwrap();
    }
}
