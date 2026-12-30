use super::{
    domain::{Role, RoleFilter, RoleStatus},
    error::RoleError,
    repository,
};
use crate::resource::{Permission, ResourceScope};
use chrono::{DateTime, Utc};
use iam_database::PgConnection;
use iam_http::SnowflakeId;

pub(crate) async fn find_by_id(
    connection: &mut PgConnection,
    domain: &str,
    id: SnowflakeId,
) -> Result<Option<Role>, RoleError> {
    Ok(repository::find_by_id(connection, domain, id).await?)
}

pub(crate) async fn lock_by_id(
    connection: &mut PgConnection,
    domain: &str,
    id: SnowflakeId,
) -> Result<Option<Role>, RoleError> {
    Ok(repository::lock_by_id(connection, domain, id).await?)
}

pub(crate) async fn find_by_code(
    connection: &mut PgConnection,
    domain: &str,
    code: &str,
) -> Result<Option<Role>, RoleError> {
    Ok(repository::find_by_code(connection, domain, code).await?)
}

#[allow(clippy::too_many_arguments)]
pub(crate) async fn insert(
    connection: &mut PgConnection,
    id: SnowflakeId,
    tenant_id: Option<SnowflakeId>,
    domain: &str,
    code: &str,
    name: &str,
    description: Option<&str>,
    is_system: bool,
    version: i64,
    now: DateTime<Utc>,
) -> Result<Role, RoleError> {
    Ok(repository::insert(
        connection,
        id,
        tenant_id,
        domain,
        code,
        name,
        description,
        is_system,
        version,
        now,
    )
    .await?)
}

#[allow(clippy::too_many_arguments)]
pub(crate) async fn update(
    connection: &mut PgConnection,
    domain: &str,
    id: SnowflakeId,
    expected_version: i64,
    name: &str,
    description: Option<&str>,
    status: RoleStatus,
    now: DateTime<Utc>,
) -> Result<Option<Role>, RoleError> {
    Ok(repository::update(
        connection,
        domain,
        id,
        expected_version,
        name,
        description,
        status,
        now,
    )
    .await?)
}

pub(crate) async fn delete(
    connection: &mut PgConnection,
    domain: &str,
    id: SnowflakeId,
    expected_version: i64,
) -> Result<bool, RoleError> {
    Ok(repository::delete(connection, domain, id, expected_version).await?)
}

pub(crate) async fn count(
    connection: &mut PgConnection,
    domain: &str,
    filter: &RoleFilter,
) -> Result<u64, RoleError> {
    Ok(repository::count(connection, domain, filter).await?)
}

pub(crate) async fn page(
    connection: &mut PgConnection,
    domain: &str,
    filter: &RoleFilter,
    sort: &[(&'static str, bool)],
    limit: i64,
    offset: i64,
) -> Result<Vec<Role>, RoleError> {
    Ok(repository::page(connection, domain, filter, sort, limit, offset).await?)
}

#[allow(clippy::too_many_arguments)]
pub(crate) async fn insert_role_permission(
    connection: &mut PgConnection,
    id: SnowflakeId,
    tenant_id: Option<SnowflakeId>,
    domain: &str,
    role_id: SnowflakeId,
    permission_id: SnowflakeId,
    granted_by: SnowflakeId,
    now: DateTime<Utc>,
) -> Result<bool, RoleError> {
    Ok(repository::insert_role_permission(
        connection,
        id,
        tenant_id,
        domain,
        role_id,
        permission_id,
        granted_by,
        now,
    )
    .await?)
}

pub(crate) async fn delete_role_permission(
    connection: &mut PgConnection,
    domain: &str,
    role_id: SnowflakeId,
    permission_id: SnowflakeId,
) -> Result<bool, RoleError> {
    Ok(repository::delete_role_permission(connection, domain, role_id, permission_id).await?)
}

pub(crate) async fn delete_role_permissions_for_role(
    connection: &mut PgConnection,
    domain: &str,
    role_id: SnowflakeId,
) -> Result<u64, RoleError> {
    Ok(repository::delete_role_permissions_for_role(connection, domain, role_id).await?)
}

pub(crate) async fn list_role_permissions(
    connection: &mut PgConnection,
    domain: &str,
    role_id: SnowflakeId,
    scope: ResourceScope,
) -> Result<Vec<Permission>, RoleError> {
    Ok(repository::list_role_permissions(connection, domain, role_id, scope).await?)
}

pub(crate) async fn list_role_permission_ids(
    connection: &mut PgConnection,
    domain: &str,
    role_id: SnowflakeId,
) -> Result<Vec<SnowflakeId>, RoleError> {
    Ok(repository::list_role_permission_ids(connection, domain, role_id).await?)
}

pub(crate) async fn count_assignments_for_role(
    connection: &mut PgConnection,
    domain: &str,
    role_id: SnowflakeId,
) -> Result<i64, RoleError> {
    Ok(repository::count_assignments_for_role(connection, domain, role_id).await?)
}

#[allow(clippy::too_many_arguments)]
pub(crate) async fn insert_member_role(
    connection: &mut PgConnection,
    id: SnowflakeId,
    tenant_id: SnowflakeId,
    domain: &str,
    member_id: SnowflakeId,
    role_id: SnowflakeId,
    assigned_by: SnowflakeId,
    now: DateTime<Utc>,
) -> Result<bool, RoleError> {
    Ok(repository::insert_member_role(
        connection,
        id,
        tenant_id,
        domain,
        member_id,
        role_id,
        assigned_by,
        now,
    )
    .await?)
}

pub(crate) async fn delete_member_role(
    connection: &mut PgConnection,
    tenant_id: SnowflakeId,
    member_id: SnowflakeId,
    role_id: SnowflakeId,
) -> Result<bool, RoleError> {
    Ok(repository::delete_member_role(connection, tenant_id, member_id, role_id).await?)
}

#[allow(clippy::too_many_arguments)]
pub(crate) async fn insert_platform_user_role(
    connection: &mut PgConnection,
    id: SnowflakeId,
    user_id: SnowflakeId,
    domain: &str,
    role_id: SnowflakeId,
    assigned_by: SnowflakeId,
    now: DateTime<Utc>,
) -> Result<bool, RoleError> {
    Ok(repository::insert_platform_user_role(
        connection,
        id,
        user_id,
        domain,
        role_id,
        assigned_by,
        now,
    )
    .await?)
}

pub(crate) async fn delete_platform_user_role(
    connection: &mut PgConnection,
    user_id: SnowflakeId,
    role_id: SnowflakeId,
) -> Result<bool, RoleError> {
    Ok(repository::delete_platform_user_role(connection, user_id, role_id).await?)
}

pub(crate) async fn list_member_roles(
    connection: &mut PgConnection,
    domain: &str,
    tenant_id: SnowflakeId,
    member_id: SnowflakeId,
) -> Result<Vec<Role>, RoleError> {
    Ok(repository::list_member_roles(connection, domain, tenant_id, member_id).await?)
}

pub(crate) async fn list_platform_user_roles(
    connection: &mut PgConnection,
    user_id: SnowflakeId,
) -> Result<Vec<Role>, RoleError> {
    Ok(repository::list_platform_user_roles(connection, user_id).await?)
}

#[cfg(test)]
pub(crate) async fn active_role_ids_for_member(
    connection: &mut PgConnection,
    tenant_id: SnowflakeId,
    member_id: SnowflakeId,
) -> Result<Vec<SnowflakeId>, RoleError> {
    Ok(repository::active_role_ids_for_member(connection, tenant_id, member_id).await?)
}

pub(crate) async fn has_active_platform_role(
    connection: &mut PgConnection,
    user_id: SnowflakeId,
) -> Result<bool, RoleError> {
    Ok(repository::has_active_platform_role(connection, user_id).await?)
}

#[allow(clippy::too_many_arguments)]
pub(crate) async fn upsert_system_role(
    connection: &mut PgConnection,
    id: SnowflakeId,
    tenant_id: Option<SnowflakeId>,
    domain: &str,
    code: &str,
    name: &str,
    description: Option<&str>,
    now: DateTime<Utc>,
) -> Result<(Role, bool), RoleError> {
    Ok(repository::upsert_system_role(
        connection,
        id,
        tenant_id,
        domain,
        code,
        name,
        description,
        now,
    )
    .await?)
}
