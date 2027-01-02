use crate::TenantStatus;
use crate::overview::domain::TenantOverview;
use crate::overview::domain::error::OverviewError;
use crate::overview::domain::repository::OverviewRepository;
use chrono::{DateTime, Utc};
use iam_database::PgConnection;
use iam_http::SnowflakeId;
use sqlx::FromRow;

#[derive(Debug, thiserror::Error)]
pub(super) enum RepositoryError {
    #[error("database operation failed")]
    Database,
}

impl From<RepositoryError> for OverviewError {
    fn from(_: RepositoryError) -> Self {
        Self::Internal
    }
}

#[derive(Debug, FromRow)]
struct OverviewRow {
    tenant_id: i64,
    code: String,
    name: String,
    status: String,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
    runtime_seconds: i64,
    member_count: i64,
    active_member_count: i64,
    disabled_member_count: i64,
    removed_member_count: i64,
    role_count: i64,
    active_role_count: i64,
    disabled_role_count: i64,
    system_role_count: i64,
    custom_role_count: i64,
    available_permission_count: i64,
    member_role_assignment_count: i64,
    role_permission_grant_count: i64,
}

impl OverviewRow {
    fn into_domain(self) -> Result<TenantOverview, RepositoryError> {
        fn count(value: i64) -> Result<u64, RepositoryError> {
            u64::try_from(value).map_err(|_| RepositoryError::Database)
        }

        Ok(TenantOverview {
            tenant_id: SnowflakeId::try_from(self.tenant_id)
                .map_err(|_| RepositoryError::Database)?,
            code: self.code,
            name: self.name,
            status: TenantStatus::parse(&self.status).ok_or(RepositoryError::Database)?,
            created_at: self.created_at,
            updated_at: self.updated_at,
            runtime_seconds: count(self.runtime_seconds)?,
            member_count: count(self.member_count)?,
            active_member_count: count(self.active_member_count)?,
            disabled_member_count: count(self.disabled_member_count)?,
            removed_member_count: count(self.removed_member_count)?,
            role_count: count(self.role_count)?,
            active_role_count: count(self.active_role_count)?,
            disabled_role_count: count(self.disabled_role_count)?,
            system_role_count: count(self.system_role_count)?,
            custom_role_count: count(self.custom_role_count)?,
            available_permission_count: count(self.available_permission_count)?,
            member_role_assignment_count: count(self.member_role_assignment_count)?,
            role_permission_grant_count: count(self.role_permission_grant_count)?,
        })
    }
}

pub(super) async fn find_by_tenant(
    connection: &mut PgConnection,
    tenant_id: SnowflakeId,
) -> Result<Option<TenantOverview>, RepositoryError> {
    let row = sqlx::query_as::<_, OverviewRow>(
        r#"SELECT
               t.id AS tenant_id,
               t.code,
               t.name,
               t.status,
               t.created_at,
               t.updated_at,
               GREATEST(FLOOR(EXTRACT(EPOCH FROM (NOW() - t.created_at)))::bigint, 0)
                   AS runtime_seconds,
               m.member_count,
               m.active_member_count,
               m.disabled_member_count,
               m.removed_member_count,
               r.role_count,
               r.active_role_count,
               r.disabled_role_count,
               r.system_role_count,
               r.custom_role_count,
               p.available_permission_count,
               tmr.member_role_assignment_count,
               rp.role_permission_grant_count
           FROM tenants t
           CROSS JOIN LATERAL (
               SELECT
                   count(*) AS member_count,
                   count(*) FILTER (WHERE status = 'active') AS active_member_count,
                   count(*) FILTER (WHERE status = 'disabled') AS disabled_member_count,
                   count(*) FILTER (WHERE status = 'removed') AS removed_member_count
               FROM tenant_members
               WHERE tenant_id = t.id
           ) m
           CROSS JOIN LATERAL (
               SELECT
                   count(*) AS role_count,
                   count(*) FILTER (WHERE status = 'active') AS active_role_count,
                   count(*) FILTER (WHERE status = 'disabled') AS disabled_role_count,
                   count(*) FILTER (WHERE is_system) AS system_role_count,
                   count(*) FILTER (WHERE NOT is_system) AS custom_role_count
               FROM roles
               WHERE tenant_id = t.id
           ) r
           CROSS JOIN LATERAL (
               SELECT count(*) AS available_permission_count
               FROM permissions p
               JOIN resources res ON res.id = p.resource_id
               WHERE p.status = 'active'
                 AND res.status = 'active'
                 AND res.scope = 'tenant'
           ) p
           CROSS JOIN LATERAL (
               SELECT count(*) AS member_role_assignment_count
               FROM tenant_member_roles
               WHERE tenant_id = t.id
           ) tmr
           CROSS JOIN LATERAL (
               SELECT count(*) AS role_permission_grant_count
               FROM role_permissions
               WHERE tenant_id = t.id
           ) rp
           WHERE t.id = $1"#,
    )
    .bind(tenant_id.get())
    .fetch_optional(&mut *connection)
    .await
    .map_err(|error| {
        crate::error::sql_error("overview.repository", error);
        RepositoryError::Database
    })?;
    row.map(OverviewRow::into_domain).transpose()
}

impl OverviewRepository for PgConnection {
    async fn find_by_tenant(
        &mut self,
        tenant_id: SnowflakeId,
    ) -> Result<Option<TenantOverview>, OverviewError> {
        self::find_by_tenant(self, tenant_id)
            .await
            .map_err(Into::into)
    }
}
