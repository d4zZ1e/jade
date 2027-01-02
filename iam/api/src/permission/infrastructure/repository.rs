use crate::permission::domain::repository::{
    AuthorizationRepository, PermissionSnapshot, PermissionStoreError, SnapshotPolicy,
};
use iam_database::PgConnection;
use iam_http::SnowflakeId;
use sqlx::FromRow;

#[derive(FromRow)]
struct PermissionRow {
    resource_code: String,
    scope: String,
    action: String,
}

#[derive(FromRow)]
struct PolicyRow {
    domain: String,
    role_id: i64,
    resource_code: String,
    action: String,
}

/// Effective permission codes of the platform workspace for an active user.
/// Mirrors `AuthorizationService::evaluate`: only active role assignments,
/// active roles, active granted permissions and active in-scope resources count.
pub(crate) async fn platform_permission_codes(
    connection: &mut PgConnection,
    user_id: SnowflakeId,
) -> Result<Vec<String>, sqlx::Error> {
    let rows: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT p.code \
         FROM platform_user_roles pur \
         JOIN users u ON u.id = pur.user_id \
         JOIN roles ro ON ro.id = pur.role_id AND ro.domain = pur.domain \
         JOIN role_permissions rp ON rp.domain = ro.domain AND rp.role_id = ro.id \
         JOIN permissions p ON p.id = rp.permission_id \
         JOIN resources r ON r.id = p.resource_id \
         WHERE pur.user_id = $1 \
           AND pur.domain = 'platform' \
           AND u.status = 'active' \
           AND ro.status = 'active' \
           AND p.status = 'active' \
           AND r.status = 'active' \
           AND r.scope = 'platform' \
         ORDER BY p.code",
    )
    .bind(user_id.get())
    .fetch_all(&mut *connection)
    .await?;
    Ok(rows)
}

/// Effective permission codes of a tenant workspace for an active member.
/// Platform-scope permissions never leak into the tenant domain.
pub(crate) async fn tenant_permission_codes(
    connection: &mut PgConnection,
    tenant_id: SnowflakeId,
    member_id: SnowflakeId,
) -> Result<Vec<String>, sqlx::Error> {
    let rows: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT p.code \
         FROM tenant_member_roles tmr \
         JOIN tenant_members tm ON tm.id = tmr.member_id AND tm.tenant_id = tmr.tenant_id \
         JOIN users u ON u.id = tm.user_id \
         JOIN tenants t ON t.id = tm.tenant_id \
         JOIN roles ro ON ro.id = tmr.role_id AND ro.domain = tmr.domain \
         JOIN role_permissions rp ON rp.domain = ro.domain AND rp.role_id = ro.id \
         JOIN permissions p ON p.id = rp.permission_id \
         JOIN resources r ON r.id = p.resource_id \
         WHERE tmr.tenant_id = $1 AND tmr.member_id = $2 \
           AND tm.status = 'active' \
           AND u.status = 'active' \
           AND t.status = 'active' \
           AND ro.status = 'active' \
           AND p.status = 'active' \
           AND r.status = 'active' \
           AND r.scope = 'tenant' \
         ORDER BY p.code",
    )
    .bind(tenant_id.get())
    .bind(member_id.get())
    .fetch_all(&mut *connection)
    .await?;
    Ok(rows)
}

async fn active_permission(
    connection: &mut PgConnection,
    permission_code: &str,
) -> Result<Option<PermissionSnapshot>, sqlx::Error> {
    let row = sqlx::query_as::<_, PermissionRow>(
        "SELECT r.code AS resource_code, r.scope, p.action \
         FROM permissions p \
         JOIN resources r ON r.id = p.resource_id \
         WHERE p.code = $1 AND p.status = 'active' AND r.status = 'active'",
    )
    .bind(permission_code)
    .fetch_optional(&mut *connection)
    .await?;
    Ok(row.map(|row| PermissionSnapshot {
        resource_code: row.resource_code,
        scope: row.scope,
        action: row.action,
    }))
}

async fn active_role_ids_for_platform_user(
    connection: &mut PgConnection,
    user_id: SnowflakeId,
) -> Result<Vec<SnowflakeId>, sqlx::Error> {
    let rows: Vec<i64> = sqlx::query_scalar(
        "SELECT r.id FROM platform_user_roles pur \
         JOIN roles r ON r.id = pur.role_id AND r.domain = pur.domain \
         JOIN users u ON u.id = pur.user_id \
         WHERE pur.user_id = $1 AND pur.domain = 'platform' \
           AND r.status = 'active' AND u.status = 'active' \
         ORDER BY r.id",
    )
    .bind(user_id.get())
    .fetch_all(&mut *connection)
    .await?;
    rows.into_iter()
        .map(|id| {
            SnowflakeId::try_from(id).map_err(|_| sqlx::Error::Decode("invalid role id".into()))
        })
        .collect()
}

async fn active_role_ids_for_member(
    connection: &mut PgConnection,
    tenant_id: SnowflakeId,
    member_id: SnowflakeId,
) -> Result<Vec<SnowflakeId>, sqlx::Error> {
    let rows: Vec<i64> = sqlx::query_scalar(
        "SELECT r.id FROM tenant_member_roles tmr \
         JOIN roles r ON r.id = tmr.role_id AND r.domain = tmr.domain \
         JOIN tenant_members tm ON tm.id = tmr.member_id AND tm.tenant_id = tmr.tenant_id \
         JOIN users u ON u.id = tm.user_id \
         JOIN tenants t ON t.id = tm.tenant_id \
         WHERE tmr.tenant_id = $1 AND tmr.member_id = $2 \
           AND r.status = 'active' AND tm.status = 'active' \
           AND u.status = 'active' AND t.status = 'active' \
         ORDER BY r.id",
    )
    .bind(tenant_id.get())
    .bind(member_id.get())
    .fetch_all(&mut *connection)
    .await?;
    rows.into_iter()
        .map(|id| {
            SnowflakeId::try_from(id).map_err(|_| sqlx::Error::Decode("invalid role id".into()))
        })
        .collect()
}

async fn active_policies(
    connection: &mut PgConnection,
    domain: &str,
) -> Result<Vec<SnapshotPolicy>, sqlx::Error> {
    let rows = sqlx::query_as::<_, PolicyRow>(
        "SELECT rp.domain, rp.role_id, r.code AS resource_code, p.action \
         FROM role_permissions rp \
         JOIN roles ro ON ro.id = rp.role_id AND ro.domain = rp.domain \
         JOIN permissions p ON p.id = rp.permission_id \
         JOIN resources r ON r.id = p.resource_id \
         WHERE rp.domain = $1 AND ro.status = 'active' \
           AND p.status = 'active' AND r.status = 'active' \
           AND r.scope = CASE WHEN $1 = 'platform' THEN 'platform' ELSE 'tenant' END \
         ORDER BY rp.role_id, p.id",
    )
    .bind(domain)
    .fetch_all(&mut *connection)
    .await?;
    rows.into_iter()
        .map(|row| {
            Ok(SnapshotPolicy {
                domain: row.domain,
                role_id: SnowflakeId::try_from(row.role_id)
                    .map_err(|_| sqlx::Error::Decode("invalid role id".into()))?,
                resource_code: row.resource_code,
                action: row.action,
            })
        })
        .collect()
}

impl AuthorizationRepository for PgConnection {
    async fn find_active_permission(
        &mut self,
        permission_code: &str,
    ) -> Result<Option<PermissionSnapshot>, PermissionStoreError> {
        active_permission(self, permission_code)
            .await
            .map_err(|_| PermissionStoreError)
    }

    async fn active_role_ids_for_platform_user(
        &mut self,
        user_id: SnowflakeId,
    ) -> Result<Vec<SnowflakeId>, PermissionStoreError> {
        active_role_ids_for_platform_user(self, user_id)
            .await
            .map_err(|_| PermissionStoreError)
    }

    async fn active_role_ids_for_member(
        &mut self,
        tenant_id: SnowflakeId,
        member_id: SnowflakeId,
    ) -> Result<Vec<SnowflakeId>, PermissionStoreError> {
        active_role_ids_for_member(self, tenant_id, member_id)
            .await
            .map_err(|_| PermissionStoreError)
    }

    async fn active_policies(
        &mut self,
        domain: &str,
    ) -> Result<Vec<SnapshotPolicy>, PermissionStoreError> {
        active_policies(self, domain)
            .await
            .map_err(|_| PermissionStoreError)
    }
}
