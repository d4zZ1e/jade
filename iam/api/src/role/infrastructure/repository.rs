use crate::resource::{Permission, PermissionStatus, ResourceScope};
use crate::role::domain::error::RoleError;
use crate::role::domain::repository::RoleRepository;
use crate::role::domain::{Role, RoleFilter, RoleStatus};
use chrono::{DateTime, Utc};
use iam_database::{DbError, PgConnection, map_known_constraints};
use iam_http::SnowflakeId;
use sqlx::{FromRow, Postgres, QueryBuilder};

#[derive(Debug)]
pub(crate) enum RepositoryError {
    CodeConflict,
    SystemNameConflict,
    Db(DbError),
}

impl From<RepositoryError> for RoleError {
    fn from(error: RepositoryError) -> Self {
        match error {
            RepositoryError::CodeConflict | RepositoryError::SystemNameConflict => {
                Self::CodeConflict
            }
            RepositoryError::Db(error) => match error {
                DbError::Conflict => Self::CodeConflict,
                _ => Self::Internal,
            },
        }
    }
}

#[derive(Debug, FromRow)]
struct RoleRow {
    id: i64,
    tenant_id: Option<i64>,
    code: String,
    name: String,
    description: Option<String>,
    status: String,
    is_system: bool,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
    version: i64,
}

impl RoleRow {
    fn into_domain(self) -> Result<Role, RepositoryError> {
        let tenant_id = self
            .tenant_id
            .map(SnowflakeId::try_from)
            .transpose()
            .map_err(|_| RepositoryError::Db(DbError::Internal))?;
        Ok(Role {
            id: SnowflakeId::try_from(self.id)
                .map_err(|_| RepositoryError::Db(DbError::Internal))?,
            tenant_id,
            code: self.code,
            name: self.name,
            description: self.description,
            status: RoleStatus::parse(&self.status)
                .ok_or(RepositoryError::Db(DbError::Internal))?,
            is_system: self.is_system,
            created_at: self.created_at,
            updated_at: self.updated_at,
            version: self.version,
        })
    }
}

pub(crate) async fn find_by_id(
    connection: &mut PgConnection,
    domain: &str,
    id: SnowflakeId,
) -> Result<Option<Role>, RepositoryError> {
    let row = sqlx::query_as::<_, RoleRow>(
        "SELECT id, tenant_id, code, name, description, status, is_system, \
                created_at, updated_at, version \
         FROM roles WHERE domain = $1 AND id = $2",
    )
    .bind(domain)
    .bind(id.get())
    .fetch_optional(&mut *connection)
    .await
    .map_err(|error| {
        RepositoryError::Db(crate::error::sql_error("role.repository", error).into())
    })?;
    row.map(RoleRow::into_domain).transpose()
}

pub(crate) async fn lock_by_id(
    connection: &mut PgConnection,
    domain: &str,
    id: SnowflakeId,
) -> Result<Option<Role>, RepositoryError> {
    let row = sqlx::query_as::<_, RoleRow>(
        "SELECT id, tenant_id, code, name, description, status, is_system, \
                created_at, updated_at, version \
         FROM roles WHERE domain = $1 AND id = $2 FOR UPDATE",
    )
    .bind(domain)
    .bind(id.get())
    .fetch_optional(&mut *connection)
    .await
    .map_err(|error| {
        RepositoryError::Db(crate::error::sql_error("role.repository", error).into())
    })?;
    row.map(RoleRow::into_domain).transpose()
}

pub(crate) async fn find_by_code(
    connection: &mut PgConnection,
    domain: &str,
    code: &str,
) -> Result<Option<Role>, RepositoryError> {
    let row = sqlx::query_as::<_, RoleRow>(
        "SELECT id, tenant_id, code, name, description, status, is_system, \
                created_at, updated_at, version \
         FROM roles WHERE domain = $1 AND code = $2",
    )
    .bind(domain)
    .bind(code)
    .fetch_optional(&mut *connection)
    .await
    .map_err(|error| {
        RepositoryError::Db(crate::error::sql_error("role.repository", error).into())
    })?;
    row.map(RoleRow::into_domain).transpose()
}

pub(crate) async fn lock_by_domain_code(
    connection: &mut PgConnection,
    domain: &str,
    code: &str,
) -> Result<Option<Role>, RepositoryError> {
    let row = sqlx::query_as::<_, RoleRow>(
        "SELECT id, tenant_id, code, name, description, status, is_system, \
                created_at, updated_at, version \
         FROM roles WHERE domain = $1 AND code = $2 FOR UPDATE",
    )
    .bind(domain)
    .bind(code)
    .fetch_optional(&mut *connection)
    .await
    .map_err(|error| {
        RepositoryError::Db(crate::error::sql_error("role.repository", error).into())
    })?;
    row.map(RoleRow::into_domain).transpose()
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
) -> Result<Role, RepositoryError> {
    let row = sqlx::query_as::<_, RoleRow>(
        "INSERT INTO roles \
             (id, tenant_id, domain, code, name, description, status, is_system, \
              created_at, updated_at, version) \
         VALUES ($1, $2, $3, $4, $5, $6, 'active', $7, $8, $8, $9) \
         RETURNING id, tenant_id, code, name, description, status, is_system, \
                   created_at, updated_at, version",
    )
    .bind(id.get())
    .bind(tenant_id.map(SnowflakeId::get))
    .bind(domain)
    .bind(code)
    .bind(name)
    .bind(description)
    .bind(is_system)
    .bind(now)
    .bind(version)
    .fetch_one(&mut *connection)
    .await
    .map_err(map_write_error)?;
    row.into_domain()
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
) -> Result<Option<Role>, RepositoryError> {
    let row = sqlx::query_as::<_, RoleRow>(
        "UPDATE roles \
         SET name = $4, description = $5, status = $6, updated_at = $7, version = version + 1 \
         WHERE domain = $1 AND id = $2 AND version = $3 AND is_system = FALSE \
         RETURNING id, tenant_id, code, name, description, status, is_system, \
                   created_at, updated_at, version",
    )
    .bind(domain)
    .bind(id.get())
    .bind(expected_version)
    .bind(name)
    .bind(description)
    .bind(status.as_str())
    .bind(now)
    .fetch_optional(&mut *connection)
    .await
    .map_err(map_write_error)?;
    row.map(RoleRow::into_domain).transpose()
}

pub(crate) async fn delete(
    connection: &mut PgConnection,
    domain: &str,
    id: SnowflakeId,
    expected_version: i64,
) -> Result<bool, RepositoryError> {
    let result = sqlx::query(
        "DELETE FROM roles WHERE domain = $1 AND id = $2 AND version = $3 AND is_system = FALSE",
    )
    .bind(domain)
    .bind(id.get())
    .bind(expected_version)
    .execute(&mut *connection)
    .await
    .map_err(map_write_error)?;
    Ok(result.rows_affected() == 1)
}

pub(crate) async fn count(
    connection: &mut PgConnection,
    domain: &str,
    filter: &RoleFilter,
) -> Result<u64, RepositoryError> {
    let mut query = QueryBuilder::<Postgres>::new("SELECT count(*) FROM roles");
    push_domain_and_filter(&mut query, domain, filter);
    let count: i64 = query
        .build_query_scalar()
        .fetch_one(&mut *connection)
        .await
        .map_err(|error| {
            RepositoryError::Db(crate::error::sql_error("role.repository", error).into())
        })?;
    u64::try_from(count).map_err(|_| RepositoryError::Db(DbError::Internal))
}

pub(crate) async fn page(
    connection: &mut PgConnection,
    domain: &str,
    filter: &RoleFilter,
    sort: &[(&'static str, bool)],
    limit: i64,
    offset: i64,
) -> Result<Vec<Role>, RepositoryError> {
    let mut query = QueryBuilder::<Postgres>::new(
        "SELECT id, tenant_id, code, name, description, status, is_system, \
                created_at, updated_at, version FROM roles",
    );
    push_domain_and_filter(&mut query, domain, filter);
    query.push(" ORDER BY ");
    for (index, (column, descending)) in sort.iter().enumerate() {
        if index > 0 {
            query.push(", ");
        }
        query.push(*column);
        query.push(if *descending { " DESC" } else { " ASC" });
    }
    query.push(" LIMIT ").push_bind(limit);
    query.push(" OFFSET ").push_bind(offset);
    let rows = query
        .build_query_as::<RoleRow>()
        .fetch_all(&mut *connection)
        .await
        .map_err(|error| {
            RepositoryError::Db(crate::error::sql_error("role.repository", error).into())
        })?;
    rows.into_iter().map(RoleRow::into_domain).collect()
}

fn push_domain_and_filter(query: &mut QueryBuilder<Postgres>, domain: &str, filter: &RoleFilter) {
    query.push(" WHERE domain = ").push_bind(domain.to_owned());
    if let Some(status) = filter.status {
        query.push(" AND status = ").push_bind(status.as_str());
    }
    if let Some(is_system) = filter.is_system {
        query.push(" AND is_system = ").push_bind(is_system);
    }
    if let Some(q) = filter.q.as_deref().map(str::trim).filter(|q| !q.is_empty()) {
        let pattern = format!("%{q}%");
        query
            .push(" AND (code ILIKE ")
            .push_bind(pattern.clone())
            .push(" OR name ILIKE ")
            .push_bind(pattern)
            .push(")");
    }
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
) -> Result<bool, RepositoryError> {
    let result = sqlx::query(
        "INSERT INTO role_permissions \
             (id, tenant_id, domain, role_id, permission_id, granted_by, created_at) \
         VALUES ($1, $2, $3, $4, $5, $6, $7) \
         ON CONFLICT (domain, role_id, permission_id) DO NOTHING",
    )
    .bind(id.get())
    .bind(tenant_id.map(SnowflakeId::get))
    .bind(domain)
    .bind(role_id.get())
    .bind(permission_id.get())
    .bind(granted_by.get())
    .bind(now)
    .execute(&mut *connection)
    .await
    .map_err(map_write_error)?;
    Ok(result.rows_affected() == 1)
}

pub(crate) async fn delete_role_permission(
    connection: &mut PgConnection,
    domain: &str,
    role_id: SnowflakeId,
    permission_id: SnowflakeId,
) -> Result<bool, RepositoryError> {
    let result = sqlx::query(
        "DELETE FROM role_permissions \
         WHERE domain = $1 AND role_id = $2 AND permission_id = $3",
    )
    .bind(domain)
    .bind(role_id.get())
    .bind(permission_id.get())
    .execute(&mut *connection)
    .await
    .map_err(map_write_error)?;
    Ok(result.rows_affected() == 1)
}

pub(crate) async fn delete_role_permissions_for_role(
    connection: &mut PgConnection,
    domain: &str,
    role_id: SnowflakeId,
) -> Result<u64, RepositoryError> {
    let result = sqlx::query("DELETE FROM role_permissions WHERE domain = $1 AND role_id = $2")
        .bind(domain)
        .bind(role_id.get())
        .execute(&mut *connection)
        .await
        .map_err(map_write_error)?;
    Ok(result.rows_affected())
}

#[derive(Debug, FromRow)]
struct RolePermissionRow {
    id: i64,
    resource_id: i64,
    resource_code: String,
    scope: String,
    action: String,
    code: String,
    status: String,
    description: Option<String>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl RolePermissionRow {
    fn into_domain(self) -> Result<Permission, RepositoryError> {
        Ok(Permission {
            id: SnowflakeId::try_from(self.id)
                .map_err(|_| RepositoryError::Db(DbError::Internal))?,
            resource_id: SnowflakeId::try_from(self.resource_id)
                .map_err(|_| RepositoryError::Db(DbError::Internal))?,
            resource_code: self.resource_code,
            scope: ResourceScope::parse(&self.scope)
                .ok_or(RepositoryError::Db(DbError::Internal))?,
            action: self.action,
            code: self.code,
            status: PermissionStatus::parse(&self.status)
                .ok_or(RepositoryError::Db(DbError::Internal))?,
            description: self.description,
            created_at: self.created_at,
            updated_at: self.updated_at,
        })
    }
}

pub(crate) async fn list_role_permissions(
    connection: &mut PgConnection,
    domain: &str,
    role_id: SnowflakeId,
    scope: ResourceScope,
) -> Result<Vec<Permission>, RepositoryError> {
    let rows = sqlx::query_as::<_, RolePermissionRow>(
        "SELECT p.id, p.resource_id, r.code AS resource_code, r.scope, p.action, p.code, \
                p.status, p.description, p.created_at, p.updated_at \
         FROM role_permissions rp \
         JOIN permissions p ON p.id = rp.permission_id \
         JOIN resources r ON r.id = p.resource_id \
         WHERE rp.domain = $1 AND rp.role_id = $2 AND r.scope = $3 \
           AND p.status = 'active' AND r.status = 'active' \
         ORDER BY p.code, p.id",
    )
    .bind(domain)
    .bind(role_id.get())
    .bind(scope.as_str())
    .fetch_all(&mut *connection)
    .await
    .map_err(|error| {
        RepositoryError::Db(crate::error::sql_error("role.repository", error).into())
    })?;
    rows.into_iter()
        .map(RolePermissionRow::into_domain)
        .collect()
}

pub(crate) async fn list_role_permission_ids(
    connection: &mut PgConnection,
    domain: &str,
    role_id: SnowflakeId,
) -> Result<Vec<SnowflakeId>, RepositoryError> {
    let rows: Vec<i64> = sqlx::query_scalar(
        "SELECT permission_id FROM role_permissions WHERE domain = $1 AND role_id = $2 ORDER BY permission_id",
    )
    .bind(domain)
    .bind(role_id.get())
    .fetch_all(&mut *connection)
    .await
    .map_err(|error| RepositoryError::Db(crate::error::sql_error("role.repository", error).into()))?;
    rows.into_iter()
        .map(|id| SnowflakeId::try_from(id).map_err(|_| RepositoryError::Db(DbError::Internal)))
        .collect()
}

pub(crate) async fn count_assignments_for_role(
    connection: &mut PgConnection,
    domain: &str,
    role_id: SnowflakeId,
) -> Result<i64, RepositoryError> {
    let count: i64 = sqlx::query_scalar(
        "SELECT \
             (SELECT count(*) FROM tenant_member_roles WHERE domain = $1 AND role_id = $2) + \
             (SELECT count(*) FROM platform_user_roles WHERE domain = $1 AND role_id = $2)",
    )
    .bind(domain)
    .bind(role_id.get())
    .fetch_one(&mut *connection)
    .await
    .map_err(|error| {
        RepositoryError::Db(crate::error::sql_error("role.repository", error).into())
    })?;
    Ok(count)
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
) -> Result<bool, RepositoryError> {
    let result = sqlx::query(
        "INSERT INTO tenant_member_roles \
             (id, tenant_id, domain, member_id, role_id, assigned_by, created_at) \
         VALUES ($1, $2, $3, $4, $5, $6, $7) \
         ON CONFLICT (tenant_id, member_id, role_id) DO NOTHING",
    )
    .bind(id.get())
    .bind(tenant_id.get())
    .bind(domain)
    .bind(member_id.get())
    .bind(role_id.get())
    .bind(assigned_by.get())
    .bind(now)
    .execute(&mut *connection)
    .await
    .map_err(map_write_error)?;
    Ok(result.rows_affected() == 1)
}

pub(crate) async fn delete_member_role(
    connection: &mut PgConnection,
    tenant_id: SnowflakeId,
    member_id: SnowflakeId,
    role_id: SnowflakeId,
) -> Result<bool, RepositoryError> {
    let result = sqlx::query(
        "DELETE FROM tenant_member_roles \
         WHERE tenant_id = $1 AND member_id = $2 AND role_id = $3",
    )
    .bind(tenant_id.get())
    .bind(member_id.get())
    .bind(role_id.get())
    .execute(&mut *connection)
    .await
    .map_err(map_write_error)?;
    Ok(result.rows_affected() == 1)
}

pub(crate) async fn insert_platform_user_role(
    connection: &mut PgConnection,
    id: SnowflakeId,
    user_id: SnowflakeId,
    domain: &str,
    role_id: SnowflakeId,
    assigned_by: SnowflakeId,
    now: DateTime<Utc>,
) -> Result<bool, RepositoryError> {
    let result = sqlx::query(
        "INSERT INTO platform_user_roles \
             (id, user_id, domain, role_id, assigned_by, created_at) \
         VALUES ($1, $2, $3, $4, $5, $6) \
         ON CONFLICT (user_id, role_id) DO NOTHING",
    )
    .bind(id.get())
    .bind(user_id.get())
    .bind(domain)
    .bind(role_id.get())
    .bind(assigned_by.get())
    .bind(now)
    .execute(&mut *connection)
    .await
    .map_err(map_write_error)?;
    Ok(result.rows_affected() == 1)
}

pub(crate) async fn delete_platform_user_role(
    connection: &mut PgConnection,
    user_id: SnowflakeId,
    role_id: SnowflakeId,
) -> Result<bool, RepositoryError> {
    let result = sqlx::query("DELETE FROM platform_user_roles WHERE user_id = $1 AND role_id = $2")
        .bind(user_id.get())
        .bind(role_id.get())
        .execute(&mut *connection)
        .await
        .map_err(map_write_error)?;
    Ok(result.rows_affected() == 1)
}

pub(crate) async fn list_member_roles(
    connection: &mut PgConnection,
    domain: &str,
    tenant_id: SnowflakeId,
    member_id: SnowflakeId,
) -> Result<Vec<Role>, RepositoryError> {
    let rows = sqlx::query_as::<_, RoleRow>(
        "SELECT id, tenant_id, code, name, description, status, is_system, \
                created_at, updated_at, version FROM ( \
             SELECT r.* FROM tenant_member_roles tmr \
             JOIN roles r ON r.id = tmr.role_id AND r.domain = tmr.domain \
             WHERE tmr.tenant_id = $1 AND tmr.member_id = $2 AND tmr.domain = $3 \
         ) r ORDER BY r.code, r.id",
    )
    .bind(tenant_id.get())
    .bind(member_id.get())
    .bind(domain)
    .fetch_all(&mut *connection)
    .await
    .map_err(|error| {
        RepositoryError::Db(crate::error::sql_error("role.repository", error).into())
    })?;
    rows.into_iter().map(RoleRow::into_domain).collect()
}

pub(crate) async fn list_platform_user_roles(
    connection: &mut PgConnection,
    user_id: SnowflakeId,
) -> Result<Vec<Role>, RepositoryError> {
    let rows = sqlx::query_as::<_, RoleRow>(
        "SELECT id, tenant_id, code, name, description, status, is_system, \
                created_at, updated_at, version FROM ( \
             SELECT r.* FROM platform_user_roles pur \
             JOIN roles r ON r.id = pur.role_id AND r.domain = pur.domain \
             WHERE pur.user_id = $1 \
         ) r ORDER BY r.code, r.id",
    )
    .bind(user_id.get())
    .fetch_all(&mut *connection)
    .await
    .map_err(|error| {
        RepositoryError::Db(crate::error::sql_error("role.repository", error).into())
    })?;
    rows.into_iter().map(RoleRow::into_domain).collect()
}

#[derive(Debug, FromRow)]
#[cfg(test)]
pub(crate) struct PolicyRow {
    pub domain: String,
    pub role_id: i64,
    pub resource_code: String,
    pub action: String,
}

#[cfg(test)]
pub(crate) async fn active_role_permissions_for_domain(
    connection: &mut PgConnection,
    domain: &str,
) -> Result<Vec<PolicyRow>, RepositoryError> {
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
    .await
    .map_err(|error| {
        RepositoryError::Db(crate::error::sql_error("role.repository", error).into())
    })?;
    Ok(rows)
}

#[cfg(test)]
pub(crate) async fn active_role_ids_for_member(
    connection: &mut PgConnection,
    tenant_id: SnowflakeId,
    member_id: SnowflakeId,
) -> Result<Vec<SnowflakeId>, RepositoryError> {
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
    .await
    .map_err(|error| {
        RepositoryError::Db(crate::error::sql_error("role.repository", error).into())
    })?;
    rows.into_iter()
        .map(|id| SnowflakeId::try_from(id).map_err(|_| RepositoryError::Db(DbError::Internal)))
        .collect()
}

#[cfg(test)]
pub(crate) async fn active_role_ids_for_platform_user(
    connection: &mut PgConnection,
    user_id: SnowflakeId,
) -> Result<Vec<SnowflakeId>, RepositoryError> {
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
    .await
    .map_err(|error| {
        RepositoryError::Db(crate::error::sql_error("role.repository", error).into())
    })?;
    rows.into_iter()
        .map(|id| SnowflakeId::try_from(id).map_err(|_| RepositoryError::Db(DbError::Internal)))
        .collect()
}

pub(crate) async fn has_active_platform_role(
    connection: &mut PgConnection,
    user_id: SnowflakeId,
) -> Result<bool, RepositoryError> {
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS ( \
             SELECT 1 FROM platform_user_roles pur \
             JOIN roles r ON r.id = pur.role_id AND r.domain = pur.domain \
             JOIN users u ON u.id = pur.user_id \
             WHERE pur.user_id = $1 AND pur.domain = 'platform' \
               AND r.status = 'active' AND u.status = 'active' \
         )",
    )
    .bind(user_id.get())
    .fetch_one(&mut *connection)
    .await
    .map_err(|error| {
        RepositoryError::Db(crate::error::sql_error("role.repository", error).into())
    })?;
    Ok(exists)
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
) -> Result<(Role, bool), RepositoryError> {
    if let Some(existing) = lock_by_domain_code(connection, domain, code).await? {
        if !existing.is_system {
            return Err(RepositoryError::SystemNameConflict);
        }
        let changed = existing.name != name
            || existing.description.as_deref() != description
            || existing.status != RoleStatus::Active;
        if !changed {
            return Ok((existing, false));
        }
        let row = sqlx::query_as::<_, RoleRow>(
            "UPDATE roles SET name = $2, description = $3, status = 'active', \
             updated_at = $4, version = version + 1 WHERE id = $1 \
             RETURNING id, tenant_id, code, name, description, status, is_system, \
                       created_at, updated_at, version",
        )
        .bind(existing.id.get())
        .bind(name)
        .bind(description)
        .bind(now)
        .fetch_one(&mut *connection)
        .await
        .map_err(map_write_error)?;
        return Ok((row.into_domain()?, true));
    }
    let role = insert(
        connection,
        id,
        tenant_id,
        domain,
        code,
        name,
        description,
        true,
        1,
        now,
    )
    .await?;
    Ok((role, true))
}

fn map_write_error(error: sqlx::Error) -> RepositoryError {
    let error = crate::error::sql_error("role.repository.write", error);
    let mapped = map_known_constraints(
        error,
        &[
            ("23505", "roles_domain_code_key", DbError::Conflict),
            ("23503", "roles_tenant_fkey", DbError::Reference),
        ],
    );
    match mapped {
        DbError::Conflict => RepositoryError::CodeConflict,
        DbError::Reference => RepositoryError::Db(DbError::Reference),
        other => RepositoryError::Db(other),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::role::domain::role_domain;
    use chrono::Utc;
    use iam_database::PgPool;

    async fn seed_parents(pool: &PgPool) {
        sqlx::query(
            "INSERT INTO tenants (id, code, name) VALUES \
             (1, 'tenant-a', 'Tenant A'), (2, 'tenant-b', 'Tenant B')",
        )
        .execute(pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO users (id, username, email, status) VALUES \
             (10, 'role.user', 'role.user@example.com', 'active')",
        )
        .execute(pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO tenant_members (id, tenant_id, user_id) VALUES \
             (20, 1, 10), (21, 2, 10)",
        )
        .execute(pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO resources (id, code, name, scope) VALUES \
             (100, 'iam:role', 'Role', 'tenant'), \
             (101, 'platform:tenant', 'Tenant', 'platform')",
        )
        .execute(pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO permissions (id, resource_id, action, code) VALUES \
             (200, 100, 'read', 'iam:role:read'), \
             (201, 101, 'read', 'platform:tenant:read')",
        )
        .execute(pool)
        .await
        .unwrap();
    }

    #[sqlx::test(migrator = "crate::HISTORICAL_MIGRATOR")]
    async fn role_repository_enforces_domain_versions_and_idempotent_relations(pool: PgPool) {
        seed_parents(&pool).await;
        let mut tx = pool.begin().await.unwrap();
        let now = Utc::now();
        let tenant_a: SnowflakeId = "1".parse().unwrap();
        let tenant_b: SnowflakeId = "2".parse().unwrap();
        let domain_a = role_domain(Some(tenant_a));
        let domain_b = role_domain(Some(tenant_b));
        assert_eq!(domain_a, "tenant:1");
        assert_eq!(domain_b, "tenant:2");

        let role = insert(
            &mut tx,
            "300".parse().unwrap(),
            Some(tenant_a),
            &domain_a,
            "admin",
            "Admin",
            None,
            false,
            1,
            now,
        )
        .await
        .unwrap();
        assert_eq!(role.version, 1);
        sqlx::query("SAVEPOINT duplicate_role")
            .execute(&mut *tx)
            .await
            .unwrap();
        let duplicate = insert(
            &mut tx,
            "301".parse().unwrap(),
            Some(tenant_a),
            &domain_a,
            "admin",
            "Duplicate",
            None,
            false,
            1,
            now,
        )
        .await;
        assert!(matches!(duplicate, Err(RepositoryError::CodeConflict)));
        sqlx::query("ROLLBACK TO SAVEPOINT duplicate_role")
            .execute(&mut *tx)
            .await
            .unwrap();

        let other_tenant_role = insert(
            &mut tx,
            "302".parse().unwrap(),
            Some(tenant_b),
            &domain_b,
            "admin",
            "Admin B",
            None,
            false,
            1,
            now,
        )
        .await
        .unwrap();
        assert!(
            find_by_id(&mut tx, &domain_a, other_tenant_role.id)
                .await
                .unwrap()
                .is_none()
        );
        assert!(
            lock_by_id(&mut tx, &domain_a, other_tenant_role.id)
                .await
                .unwrap()
                .is_none()
        );

        let updated = update(
            &mut tx,
            &domain_a,
            role.id,
            1,
            "Admin Updated",
            Some("description"),
            RoleStatus::Active,
            now,
        )
        .await
        .unwrap()
        .unwrap();
        assert_eq!(updated.version, 2);
        assert_eq!(updated.name, "Admin Updated");
        assert!(
            update(
                &mut tx,
                &domain_a,
                role.id,
                1,
                "Stale",
                None,
                RoleStatus::Active,
                now,
            )
            .await
            .unwrap()
            .is_none()
        );
        assert!(
            update(
                &mut tx,
                &domain_b,
                role.id,
                2,
                "Cross Domain",
                None,
                RoleStatus::Active,
                now,
            )
            .await
            .unwrap()
            .is_none()
        );

        assert!(
            insert_role_permission(
                &mut tx,
                "700".parse().unwrap(),
                Some(tenant_a),
                &domain_a,
                role.id,
                "200".parse().unwrap(),
                "10".parse().unwrap(),
                now,
            )
            .await
            .unwrap()
        );
        assert!(
            !insert_role_permission(
                &mut tx,
                "701".parse().unwrap(),
                Some(tenant_a),
                &domain_a,
                role.id,
                "200".parse().unwrap(),
                "10".parse().unwrap(),
                now,
            )
            .await
            .unwrap()
        );
        let permissions = list_role_permissions(&mut tx, &domain_a, role.id, ResourceScope::Tenant)
            .await
            .unwrap();
        assert_eq!(permissions.len(), 1);
        assert_eq!(permissions[0].code, "iam:role:read");
        let policies = active_role_permissions_for_domain(&mut tx, &domain_a)
            .await
            .unwrap();
        assert_eq!(policies.len(), 1);
        assert_eq!(policies[0].domain, domain_a);
        assert_eq!(policies[0].role_id, role.id.get());
        assert_eq!(policies[0].resource_code, "iam:role");
        assert_eq!(policies[0].action, "read");

        // Cross-domain grant fails the composite foreign key.
        sqlx::query("SAVEPOINT cross_domain_grant")
            .execute(&mut *tx)
            .await
            .unwrap();
        assert!(
            insert_role_permission(
                &mut tx,
                "702".parse().unwrap(),
                Some(tenant_b),
                &domain_b,
                role.id,
                "200".parse().unwrap(),
                "10".parse().unwrap(),
                now,
            )
            .await
            .is_err()
        );
        sqlx::query("ROLLBACK TO SAVEPOINT cross_domain_grant")
            .execute(&mut *tx)
            .await
            .unwrap();
        assert!(
            delete_role_permission(&mut tx, &domain_a, role.id, "200".parse().unwrap())
                .await
                .unwrap()
        );
        assert!(
            !delete_role_permission(&mut tx, &domain_a, role.id, "200".parse().unwrap())
                .await
                .unwrap()
        );

        assert!(
            insert_member_role(
                &mut tx,
                "800".parse().unwrap(),
                tenant_a,
                &domain_a,
                "20".parse().unwrap(),
                role.id,
                "10".parse().unwrap(),
                now,
            )
            .await
            .unwrap()
        );
        assert!(
            !insert_member_role(
                &mut tx,
                "801".parse().unwrap(),
                tenant_a,
                &domain_a,
                "20".parse().unwrap(),
                role.id,
                "10".parse().unwrap(),
                now,
            )
            .await
            .unwrap()
        );
        sqlx::query("SAVEPOINT cross_tenant_member")
            .execute(&mut *tx)
            .await
            .unwrap();
        assert!(
            insert_member_role(
                &mut tx,
                "802".parse().unwrap(),
                tenant_a,
                &domain_a,
                "21".parse().unwrap(),
                role.id,
                "10".parse().unwrap(),
                now,
            )
            .await
            .is_err()
        );
        sqlx::query("ROLLBACK TO SAVEPOINT cross_tenant_member")
            .execute(&mut *tx)
            .await
            .unwrap();
        assert_eq!(
            active_role_ids_for_member(&mut tx, tenant_a, "20".parse().unwrap())
                .await
                .unwrap(),
            vec![role.id]
        );
        assert_eq!(
            count_assignments_for_role(&mut tx, &domain_a, role.id)
                .await
                .unwrap(),
            1
        );
        let member_roles = list_member_roles(&mut tx, &domain_a, tenant_a, "20".parse().unwrap())
            .await
            .unwrap();
        assert_eq!(member_roles.len(), 1);

        let platform_role = insert(
            &mut tx,
            "303".parse().unwrap(),
            None,
            "platform",
            "platform_admin",
            "Platform Admin",
            None,
            true,
            1,
            now,
        )
        .await
        .unwrap();
        assert!(
            insert_role_permission(
                &mut tx,
                "703".parse().unwrap(),
                None,
                "platform",
                platform_role.id,
                "201".parse().unwrap(),
                "10".parse().unwrap(),
                now,
            )
            .await
            .unwrap()
        );
        let platform_policies = active_role_permissions_for_domain(&mut tx, "platform")
            .await
            .unwrap();
        assert_eq!(platform_policies.len(), 1);
        assert!(
            insert_platform_user_role(
                &mut tx,
                "900".parse().unwrap(),
                "10".parse().unwrap(),
                "platform",
                platform_role.id,
                "10".parse().unwrap(),
                now,
            )
            .await
            .unwrap()
        );
        assert!(
            !insert_platform_user_role(
                &mut tx,
                "901".parse().unwrap(),
                "10".parse().unwrap(),
                "platform",
                platform_role.id,
                "10".parse().unwrap(),
                now,
            )
            .await
            .unwrap()
        );
        sqlx::query("SAVEPOINT cross_domain_user_role")
            .execute(&mut *tx)
            .await
            .unwrap();
        assert!(
            insert_platform_user_role(
                &mut tx,
                "902".parse().unwrap(),
                "10".parse().unwrap(),
                "platform",
                role.id,
                "10".parse().unwrap(),
                now,
            )
            .await
            .is_err()
        );
        sqlx::query("ROLLBACK TO SAVEPOINT cross_domain_user_role")
            .execute(&mut *tx)
            .await
            .unwrap();
        assert_eq!(
            active_role_ids_for_platform_user(&mut tx, "10".parse().unwrap())
                .await
                .unwrap(),
            vec![platform_role.id]
        );
        assert!(
            has_active_platform_role(&mut tx, "10".parse().unwrap())
                .await
                .unwrap()
        );
        let user_roles = list_platform_user_roles(&mut tx, "10".parse().unwrap())
            .await
            .unwrap();
        assert_eq!(user_roles.len(), 1);

        // Disabled roles disappear from authorization snapshots immediately.
        sqlx::query("UPDATE roles SET status = 'disabled' WHERE id = $1")
            .bind(role.id.get())
            .execute(&mut *tx)
            .await
            .unwrap();
        assert!(
            active_role_ids_for_member(&mut tx, tenant_a, "20".parse().unwrap())
                .await
                .unwrap()
                .is_empty()
        );

        // Switching to a new system-role name that collides with an ordinary
        // role fails safely.
        insert(
            &mut tx,
            "304".parse().unwrap(),
            Some(tenant_a),
            &domain_a,
            "tenant_admin",
            "Ordinary",
            None,
            false,
            1,
            now,
        )
        .await
        .unwrap();
        sqlx::query("SAVEPOINT system_name_collision")
            .execute(&mut *tx)
            .await
            .unwrap();
        let collision = upsert_system_role(
            &mut tx,
            "305".parse().unwrap(),
            Some(tenant_a),
            &domain_a,
            "tenant_admin",
            "Tenant Admin",
            None,
            now,
        )
        .await;
        assert!(matches!(
            collision,
            Err(RepositoryError::SystemNameConflict)
        ));
        sqlx::query("ROLLBACK TO SAVEPOINT system_name_collision")
            .execute(&mut *tx)
            .await
            .unwrap();

        let (system_role, changed) = upsert_system_role(
            &mut tx,
            "306".parse().unwrap(),
            Some(tenant_a),
            &domain_a,
            "system_manager",
            "System Manager",
            None,
            now,
        )
        .await
        .unwrap();
        assert!(changed);
        assert!(system_role.is_system);
        let (again, changed) = upsert_system_role(
            &mut tx,
            "307".parse().unwrap(),
            Some(tenant_a),
            &domain_a,
            "system_manager",
            "System Manager",
            None,
            now,
        )
        .await
        .unwrap();
        assert!(!changed);
        assert_eq!(again.id, system_role.id);
        let (renamed, changed) = upsert_system_role(
            &mut tx,
            "308".parse().unwrap(),
            Some(tenant_a),
            &domain_a,
            "system_manager",
            "Renamed Manager",
            None,
            now,
        )
        .await
        .unwrap();
        assert!(changed);
        assert_eq!(renamed.version, 2);
        assert!(
            !delete(&mut tx, &domain_a, system_role.id, renamed.version)
                .await
                .unwrap()
        );

        tx.rollback().await.unwrap();
        let mut connection = pool.acquire().await.unwrap();
        assert!(
            find_by_id(&mut connection, &domain_a, role.id)
                .await
                .unwrap()
                .is_none()
        );
    }

    #[sqlx::test(migrator = "crate::HISTORICAL_MIGRATOR")]
    async fn role_delete_matches_version_and_requires_relations_cleaned(pool: PgPool) {
        seed_parents(&pool).await;
        let mut tx = pool.begin().await.unwrap();
        let now = Utc::now();
        let tenant_a: SnowflakeId = "1".parse().unwrap();
        let domain_a = role_domain(Some(tenant_a));
        let role = insert(
            &mut tx,
            "400".parse().unwrap(),
            Some(tenant_a),
            &domain_a,
            "deletable",
            "Deletable",
            None,
            false,
            1,
            now,
        )
        .await
        .unwrap();
        assert!(
            !delete(&mut tx, &domain_a, role.id, 2).await.unwrap(),
            "stale version must not delete"
        );
        assert!(!delete(&mut tx, "tenant:2", role.id, 1).await.unwrap());
        assert!(delete(&mut tx, &domain_a, role.id, 1).await.unwrap());
        tx.commit().await.unwrap();
        let mut connection = pool.acquire().await.unwrap();
        assert!(
            find_by_id(&mut connection, &domain_a, role.id)
                .await
                .unwrap()
                .is_none()
        );
    }
}

#[allow(clippy::items_after_test_module)]
impl RoleRepository for PgConnection {
    async fn find_by_id(
        &mut self,
        domain: &str,
        id: SnowflakeId,
    ) -> Result<Option<Role>, RoleError> {
        self::find_by_id(self, domain, id).await.map_err(Into::into)
    }

    async fn lock_by_id(
        &mut self,
        domain: &str,
        id: SnowflakeId,
    ) -> Result<Option<Role>, RoleError> {
        self::lock_by_id(self, domain, id).await.map_err(Into::into)
    }

    async fn find_by_code(&mut self, domain: &str, code: &str) -> Result<Option<Role>, RoleError> {
        self::find_by_code(self, domain, code)
            .await
            .map_err(Into::into)
    }

    async fn insert(
        &mut self,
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
        self::insert(
            self,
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
        .await
        .map_err(Into::into)
    }

    async fn update(
        &mut self,
        domain: &str,
        id: SnowflakeId,
        expected_version: i64,
        name: &str,
        description: Option<&str>,
        status: RoleStatus,
        now: DateTime<Utc>,
    ) -> Result<Option<Role>, RoleError> {
        self::update(
            self,
            domain,
            id,
            expected_version,
            name,
            description,
            status,
            now,
        )
        .await
        .map_err(Into::into)
    }

    async fn delete(
        &mut self,
        domain: &str,
        id: SnowflakeId,
        expected_version: i64,
    ) -> Result<bool, RoleError> {
        self::delete(self, domain, id, expected_version)
            .await
            .map_err(Into::into)
    }

    async fn count(&mut self, domain: &str, filter: &RoleFilter) -> Result<u64, RoleError> {
        self::count(self, domain, filter).await.map_err(Into::into)
    }

    async fn page(
        &mut self,
        domain: &str,
        filter: &RoleFilter,
        sort: &[(&'static str, bool)],
        limit: i64,
        offset: i64,
    ) -> Result<Vec<Role>, RoleError> {
        self::page(self, domain, filter, sort, limit, offset)
            .await
            .map_err(Into::into)
    }

    async fn insert_role_permission(
        &mut self,
        id: SnowflakeId,
        tenant_id: Option<SnowflakeId>,
        domain: &str,
        role_id: SnowflakeId,
        permission_id: SnowflakeId,
        granted_by: SnowflakeId,
        now: DateTime<Utc>,
    ) -> Result<bool, RoleError> {
        self::insert_role_permission(
            self,
            id,
            tenant_id,
            domain,
            role_id,
            permission_id,
            granted_by,
            now,
        )
        .await
        .map_err(Into::into)
    }

    async fn delete_role_permission(
        &mut self,
        domain: &str,
        role_id: SnowflakeId,
        permission_id: SnowflakeId,
    ) -> Result<bool, RoleError> {
        self::delete_role_permission(self, domain, role_id, permission_id)
            .await
            .map_err(Into::into)
    }

    async fn delete_role_permissions_for_role(
        &mut self,
        domain: &str,
        role_id: SnowflakeId,
    ) -> Result<u64, RoleError> {
        self::delete_role_permissions_for_role(self, domain, role_id)
            .await
            .map_err(Into::into)
    }

    async fn list_role_permissions(
        &mut self,
        domain: &str,
        role_id: SnowflakeId,
        scope: ResourceScope,
    ) -> Result<Vec<Permission>, RoleError> {
        self::list_role_permissions(self, domain, role_id, scope)
            .await
            .map_err(Into::into)
    }

    async fn list_role_permission_ids(
        &mut self,
        domain: &str,
        role_id: SnowflakeId,
    ) -> Result<Vec<SnowflakeId>, RoleError> {
        self::list_role_permission_ids(self, domain, role_id)
            .await
            .map_err(Into::into)
    }

    async fn count_assignments_for_role(
        &mut self,
        domain: &str,
        role_id: SnowflakeId,
    ) -> Result<i64, RoleError> {
        self::count_assignments_for_role(self, domain, role_id)
            .await
            .map_err(Into::into)
    }

    async fn insert_member_role(
        &mut self,
        id: SnowflakeId,
        tenant_id: SnowflakeId,
        domain: &str,
        member_id: SnowflakeId,
        role_id: SnowflakeId,
        assigned_by: SnowflakeId,
        now: DateTime<Utc>,
    ) -> Result<bool, RoleError> {
        self::insert_member_role(
            self,
            id,
            tenant_id,
            domain,
            member_id,
            role_id,
            assigned_by,
            now,
        )
        .await
        .map_err(Into::into)
    }

    async fn delete_member_role(
        &mut self,
        tenant_id: SnowflakeId,
        member_id: SnowflakeId,
        role_id: SnowflakeId,
    ) -> Result<bool, RoleError> {
        self::delete_member_role(self, tenant_id, member_id, role_id)
            .await
            .map_err(Into::into)
    }

    async fn insert_platform_user_role(
        &mut self,
        id: SnowflakeId,
        user_id: SnowflakeId,
        domain: &str,
        role_id: SnowflakeId,
        assigned_by: SnowflakeId,
        now: DateTime<Utc>,
    ) -> Result<bool, RoleError> {
        self::insert_platform_user_role(self, id, user_id, domain, role_id, assigned_by, now)
            .await
            .map_err(Into::into)
    }

    async fn delete_platform_user_role(
        &mut self,
        user_id: SnowflakeId,
        role_id: SnowflakeId,
    ) -> Result<bool, RoleError> {
        self::delete_platform_user_role(self, user_id, role_id)
            .await
            .map_err(Into::into)
    }

    async fn list_member_roles(
        &mut self,
        domain: &str,
        tenant_id: SnowflakeId,
        member_id: SnowflakeId,
    ) -> Result<Vec<Role>, RoleError> {
        self::list_member_roles(self, domain, tenant_id, member_id)
            .await
            .map_err(Into::into)
    }

    async fn list_platform_user_roles(
        &mut self,
        user_id: SnowflakeId,
    ) -> Result<Vec<Role>, RoleError> {
        self::list_platform_user_roles(self, user_id)
            .await
            .map_err(Into::into)
    }

    #[cfg(test)]
    async fn active_role_ids_for_member(
        &mut self,
        tenant_id: SnowflakeId,
        member_id: SnowflakeId,
    ) -> Result<Vec<SnowflakeId>, RoleError> {
        self::active_role_ids_for_member(self, tenant_id, member_id)
            .await
            .map_err(Into::into)
    }

    async fn has_active_platform_role(&mut self, user_id: SnowflakeId) -> Result<bool, RoleError> {
        self::has_active_platform_role(self, user_id)
            .await
            .map_err(Into::into)
    }

    async fn upsert_system_role(
        &mut self,
        id: SnowflakeId,
        tenant_id: Option<SnowflakeId>,
        domain: &str,
        code: &str,
        name: &str,
        description: Option<&str>,
        now: DateTime<Utc>,
    ) -> Result<(Role, bool), RoleError> {
        self::upsert_system_role(self, id, tenant_id, domain, code, name, description, now)
            .await
            .map_err(Into::into)
    }
}
