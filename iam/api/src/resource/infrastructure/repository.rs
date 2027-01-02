use crate::resource::domain::error::ResourceError;
use crate::resource::domain::repository::{ResourceRepository, UpsertOutcome};
use crate::resource::domain::{
    Permission, PermissionFilter, PermissionStatus, Resource, ResourceFilter, ResourceScope,
    ResourceStatus,
};
use chrono::{DateTime, Utc};
use iam_database::{DbError, PgConnection, map_known_constraints};
use iam_http::SnowflakeId;
use sqlx::{FromRow, Postgres, QueryBuilder};

#[derive(Debug)]
pub(super) enum RepositoryError {
    Conflict,
    ScopeConflict,
    SemanticConflict,
    Db(DbError),
}

impl From<RepositoryError> for ResourceError {
    fn from(error: RepositoryError) -> Self {
        match error {
            RepositoryError::Conflict => Self::Conflict,
            RepositoryError::ScopeConflict | RepositoryError::SemanticConflict => {
                Self::ScopeConflict
            }
            RepositoryError::Db(error) => match error {
                DbError::Conflict => Self::Conflict,
                _ => Self::Internal,
            },
        }
    }
}

#[derive(Debug, FromRow)]
struct ResourceRow {
    id: i64,
    code: String,
    name: String,
    scope: String,
    status: String,
    description: Option<String>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl ResourceRow {
    fn into_domain(self) -> Result<Resource, RepositoryError> {
        Ok(Resource {
            id: SnowflakeId::try_from(self.id)
                .map_err(|_| RepositoryError::Db(DbError::Internal))?,
            code: self.code,
            name: self.name,
            scope: ResourceScope::parse(&self.scope)
                .ok_or(RepositoryError::Db(DbError::Internal))?,
            status: ResourceStatus::parse(&self.status)
                .ok_or(RepositoryError::Db(DbError::Internal))?,
            description: self.description,
            created_at: self.created_at,
            updated_at: self.updated_at,
        })
    }
}

#[derive(Debug, FromRow)]
struct PermissionRow {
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

impl PermissionRow {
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

pub(super) async fn find_resource_by_id(
    connection: &mut PgConnection,
    id: SnowflakeId,
) -> Result<Option<Resource>, RepositoryError> {
    let row = sqlx::query_as::<_, ResourceRow>(
        "SELECT id, code, name, scope, status, description, created_at, updated_at \
         FROM resources WHERE id = $1",
    )
    .bind(id.get())
    .fetch_optional(&mut *connection)
    .await
    .map_err(|error| {
        RepositoryError::Db(crate::error::sql_error("resource.repository", error).into())
    })?;
    row.map(ResourceRow::into_domain).transpose()
}

pub(super) async fn lock_resource_by_code(
    connection: &mut PgConnection,
    code: &str,
) -> Result<Option<Resource>, RepositoryError> {
    let row = sqlx::query_as::<_, ResourceRow>(
        "SELECT id, code, name, scope, status, description, created_at, updated_at \
         FROM resources WHERE code = $1 FOR UPDATE",
    )
    .bind(code)
    .fetch_optional(&mut *connection)
    .await
    .map_err(|error| {
        RepositoryError::Db(crate::error::sql_error("resource.repository", error).into())
    })?;
    row.map(ResourceRow::into_domain).transpose()
}

pub(super) async fn upsert_resource(
    connection: &mut PgConnection,
    id: SnowflakeId,
    code: &str,
    name: &str,
    scope: ResourceScope,
    description: Option<&str>,
    now: DateTime<Utc>,
) -> Result<UpsertOutcome<Resource>, RepositoryError> {
    if let Some(existing) = lock_resource_by_code(connection, code).await? {
        if existing.scope != scope {
            return Err(RepositoryError::ScopeConflict);
        }
        let changed = existing.name != name
            || existing.description.as_deref() != description
            || existing.status != ResourceStatus::Active;
        if !changed {
            return Ok(UpsertOutcome {
                value: existing,
                changed: false,
            });
        }
        sqlx::query(
            "UPDATE resources SET name = $2, description = $3, status = 'active', updated_at = $4 \
             WHERE id = $1",
        )
        .bind(existing.id.get())
        .bind(name)
        .bind(description)
        .bind(now)
        .execute(&mut *connection)
        .await
        .map_err(map_write_error)?;
        let value = find_resource_by_id(connection, existing.id)
            .await?
            .ok_or(RepositoryError::Db(DbError::Internal))?;
        return Ok(UpsertOutcome {
            value,
            changed: true,
        });
    }

    let row = sqlx::query_as::<_, ResourceRow>(
        "INSERT INTO resources \
             (id, code, name, scope, status, description, created_at, updated_at) \
         VALUES ($1, $2, $3, $4, 'active', $5, $6, $6) \
         RETURNING id, code, name, scope, status, description, created_at, updated_at",
    )
    .bind(id.get())
    .bind(code)
    .bind(name)
    .bind(scope.as_str())
    .bind(description)
    .bind(now)
    .fetch_one(&mut *connection)
    .await
    .map_err(map_write_error)?;
    Ok(UpsertOutcome {
        value: row.into_domain()?,
        changed: true,
    })
}

pub(super) async fn disable_missing_resources(
    connection: &mut PgConnection,
    keep_codes: &[String],
    now: DateTime<Utc>,
) -> Result<Vec<Resource>, RepositoryError> {
    let rows = sqlx::query_as::<_, ResourceRow>(
        "UPDATE resources SET status = 'disabled', updated_at = $2 \
         WHERE status = 'active' AND NOT (code = ANY($1)) \
         RETURNING id, code, name, scope, status, description, created_at, updated_at",
    )
    .bind(keep_codes.to_vec())
    .bind(now)
    .fetch_all(&mut *connection)
    .await
    .map_err(map_write_error)?;
    rows.into_iter().map(ResourceRow::into_domain).collect()
}

pub(super) async fn count_resources(
    connection: &mut PgConnection,
    filter: &ResourceFilter,
) -> Result<u64, RepositoryError> {
    let mut query = QueryBuilder::<Postgres>::new("SELECT count(*) FROM resources");
    push_resource_filter(&mut query, filter);
    let count: i64 = query
        .build_query_scalar()
        .fetch_one(&mut *connection)
        .await
        .map_err(|error| {
            RepositoryError::Db(crate::error::sql_error("resource.repository", error).into())
        })?;
    u64::try_from(count).map_err(|_| RepositoryError::Db(DbError::Internal))
}

pub(super) async fn page_resources(
    connection: &mut PgConnection,
    filter: &ResourceFilter,
    sort: &[(&'static str, bool)],
    limit: i64,
    offset: i64,
) -> Result<Vec<Resource>, RepositoryError> {
    let mut query = QueryBuilder::<Postgres>::new(
        "SELECT id, code, name, scope, status, description, created_at, updated_at FROM resources",
    );
    push_resource_filter(&mut query, filter);
    push_order(&mut query, sort, &["id"]);
    query.push(" LIMIT ").push_bind(limit);
    query.push(" OFFSET ").push_bind(offset);
    let rows = query
        .build_query_as::<ResourceRow>()
        .fetch_all(&mut *connection)
        .await
        .map_err(|error| {
            RepositoryError::Db(crate::error::sql_error("resource.repository", error).into())
        })?;
    rows.into_iter().map(ResourceRow::into_domain).collect()
}

fn push_resource_filter(query: &mut QueryBuilder<Postgres>, filter: &ResourceFilter) {
    let mut started = false;
    let mut push_and = |query: &mut QueryBuilder<Postgres>| {
        query.push(if started { " AND " } else { " WHERE " });
        started = true;
    };
    if let Some(scope) = filter.scope {
        push_and(query);
        query.push("scope = ").push_bind(scope.as_str());
    }
    if let Some(status) = filter.status {
        push_and(query);
        query.push("status = ").push_bind(status.as_str());
    }
    if let Some(q) = filter.q.as_deref().map(str::trim).filter(|q| !q.is_empty()) {
        push_and(query);
        let pattern = format!("%{q}%");
        query
            .push("(code ILIKE ")
            .push_bind(pattern.clone())
            .push(" OR name ILIKE ")
            .push_bind(pattern)
            .push(")");
    }
}

#[cfg(test)]
pub(super) async fn find_permission_by_code(
    connection: &mut PgConnection,
    code: &str,
) -> Result<Option<Permission>, RepositoryError> {
    let row = sqlx::query_as::<_, PermissionRow>(
        "SELECT p.id, p.resource_id, r.code AS resource_code, r.scope, p.action, p.code, \
                p.status, p.description, p.created_at, p.updated_at \
         FROM permissions p JOIN resources r ON r.id = p.resource_id WHERE p.code = $1",
    )
    .bind(code)
    .fetch_optional(&mut *connection)
    .await
    .map_err(|error| {
        RepositoryError::Db(crate::error::sql_error("resource.repository", error).into())
    })?;
    row.map(PermissionRow::into_domain).transpose()
}

pub(super) async fn find_permission_by_id(
    connection: &mut PgConnection,
    id: SnowflakeId,
) -> Result<Option<Permission>, RepositoryError> {
    let row = sqlx::query_as::<_, PermissionRow>(
        "SELECT p.id, p.resource_id, r.code AS resource_code, r.scope, p.action, p.code, \
                p.status, p.description, p.created_at, p.updated_at \
         FROM permissions p JOIN resources r ON r.id = p.resource_id WHERE p.id = $1",
    )
    .bind(id.get())
    .fetch_optional(&mut *connection)
    .await
    .map_err(|error| {
        RepositoryError::Db(crate::error::sql_error("resource.repository", error).into())
    })?;
    row.map(PermissionRow::into_domain).transpose()
}

#[cfg(test)]
pub(super) async fn find_active_permission_by_id(
    connection: &mut PgConnection,
    id: SnowflakeId,
) -> Result<Option<Permission>, RepositoryError> {
    let row = sqlx::query_as::<_, PermissionRow>(
        "SELECT p.id, p.resource_id, r.code AS resource_code, r.scope, p.action, p.code, \
                p.status, p.description, p.created_at, p.updated_at \
         FROM permissions p JOIN resources r ON r.id = p.resource_id \
         WHERE p.id = $1 AND p.status = 'active' AND r.status = 'active'",
    )
    .bind(id.get())
    .fetch_optional(&mut *connection)
    .await
    .map_err(|error| {
        RepositoryError::Db(crate::error::sql_error("resource.repository", error).into())
    })?;
    row.map(PermissionRow::into_domain).transpose()
}

pub(super) async fn find_active_permission_by_code(
    connection: &mut PgConnection,
    code: &str,
) -> Result<Option<Permission>, RepositoryError> {
    let row = sqlx::query_as::<_, PermissionRow>(
        "SELECT p.id, p.resource_id, r.code AS resource_code, r.scope, p.action, p.code, \
                p.status, p.description, p.created_at, p.updated_at \
         FROM permissions p JOIN resources r ON r.id = p.resource_id \
         WHERE p.code = $1 AND p.status = 'active' AND r.status = 'active'",
    )
    .bind(code)
    .fetch_optional(&mut *connection)
    .await
    .map_err(|error| {
        RepositoryError::Db(crate::error::sql_error("resource.repository", error).into())
    })?;
    row.map(PermissionRow::into_domain).transpose()
}

pub(super) async fn find_active_permissions_by_codes(
    connection: &mut PgConnection,
    codes: &[&str],
) -> Result<Vec<Permission>, RepositoryError> {
    let rows = sqlx::query_as::<_, PermissionRow>(
        "SELECT p.id, p.resource_id, r.code AS resource_code, r.scope, p.action, p.code, \
                p.status, p.description, p.created_at, p.updated_at \
         FROM permissions p JOIN resources r ON r.id = p.resource_id \
         WHERE p.code = ANY($1) AND p.status = 'active' AND r.status = 'active' \
         ORDER BY p.code",
    )
    .bind(
        codes
            .iter()
            .map(|code| (*code).to_owned())
            .collect::<Vec<_>>(),
    )
    .fetch_all(&mut *connection)
    .await
    .map_err(|error| {
        RepositoryError::Db(crate::error::sql_error("resource.repository", error).into())
    })?;
    rows.into_iter().map(PermissionRow::into_domain).collect()
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn upsert_permission(
    connection: &mut PgConnection,
    id: SnowflakeId,
    resource_id: SnowflakeId,
    action: &str,
    code: &str,
    description: Option<&str>,
    now: DateTime<Utc>,
) -> Result<UpsertOutcome<Permission>, RepositoryError> {
    let existing = {
        sqlx::query_as::<_, PermissionRow>(
            "SELECT p.id, p.resource_id, r.code AS resource_code, r.scope, p.action, p.code, \
                    p.status, p.description, p.created_at, p.updated_at \
             FROM permissions p JOIN resources r ON r.id = p.resource_id \
             WHERE p.code = $1 FOR UPDATE OF p",
        )
        .bind(code)
        .fetch_optional(&mut *connection)
        .await
        .map_err(|error| {
            RepositoryError::Db(crate::error::sql_error("resource.repository", error).into())
        })?
        .map(PermissionRow::into_domain)
        .transpose()?
    };
    if let Some(existing) = existing {
        if existing.resource_id != resource_id || existing.action != action {
            return Err(RepositoryError::SemanticConflict);
        }
        let changed = existing.description.as_deref() != description
            || existing.status != PermissionStatus::Active;
        if !changed {
            return Ok(UpsertOutcome {
                value: existing,
                changed: false,
            });
        }
        sqlx::query(
            "UPDATE permissions SET description = $2, status = 'active', updated_at = $3 \
             WHERE id = $1",
        )
        .bind(existing.id.get())
        .bind(description)
        .bind(now)
        .execute(&mut *connection)
        .await
        .map_err(map_write_error)?;
        let value = find_permission_by_id(connection, existing.id)
            .await?
            .ok_or(RepositoryError::Db(DbError::Internal))?;
        return Ok(UpsertOutcome {
            value,
            changed: true,
        });
    }

    sqlx::query(
        "INSERT INTO permissions (id, resource_id, action, code, status, description, created_at, updated_at) \
         VALUES ($1, $2, $3, $4, 'active', $5, $6, $6)",
    )
    .bind(id.get())
    .bind(resource_id.get())
    .bind(action)
    .bind(code)
    .bind(description)
    .bind(now)
    .execute(&mut *connection)
    .await
    .map_err(map_write_error)?;
    let value = find_permission_by_id(connection, id)
        .await?
        .ok_or(RepositoryError::Db(DbError::Internal))?;
    Ok(UpsertOutcome {
        value,
        changed: true,
    })
}

pub(super) async fn disable_missing_permissions(
    connection: &mut PgConnection,
    keep_codes: &[String],
    now: DateTime<Utc>,
) -> Result<Vec<Permission>, RepositoryError> {
    let rows = sqlx::query_as::<_, PermissionRow>(
        "UPDATE permissions AS p SET status = 'disabled', updated_at = $2 \
         FROM resources AS r \
         WHERE r.id = p.resource_id AND p.status = 'active' \
           AND NOT (p.code = ANY($1)) \
         RETURNING p.id, p.resource_id, r.code AS resource_code, r.scope, p.action, p.code, \
                   p.status, p.description, p.created_at, p.updated_at",
    )
    .bind(keep_codes.to_vec())
    .bind(now)
    .fetch_all(&mut *connection)
    .await
    .map_err(map_write_error)?;
    rows.into_iter().map(PermissionRow::into_domain).collect()
}

pub(super) async fn count_permissions(
    connection: &mut PgConnection,
    filter: &PermissionFilter,
) -> Result<u64, RepositoryError> {
    let mut query = QueryBuilder::<Postgres>::new(
        "SELECT count(*) FROM permissions p JOIN resources r ON r.id = p.resource_id",
    );
    push_permission_filter(&mut query, filter);
    let count: i64 = query
        .build_query_scalar()
        .fetch_one(&mut *connection)
        .await
        .map_err(|error| {
            RepositoryError::Db(crate::error::sql_error("resource.repository", error).into())
        })?;
    u64::try_from(count).map_err(|_| RepositoryError::Db(DbError::Internal))
}

pub(super) async fn page_permissions(
    connection: &mut PgConnection,
    filter: &PermissionFilter,
    sort: &[(&'static str, bool)],
    limit: i64,
    offset: i64,
) -> Result<Vec<Permission>, RepositoryError> {
    let mut query = QueryBuilder::<Postgres>::new(
        "SELECT p.id, p.resource_id, r.code AS resource_code, r.scope, p.action, p.code, \
                p.status, p.description, p.created_at, p.updated_at \
         FROM permissions p JOIN resources r ON r.id = p.resource_id",
    );
    push_permission_filter(&mut query, filter);
    push_order(&mut query, sort, &["p.id"]);
    query.push(" LIMIT ").push_bind(limit);
    query.push(" OFFSET ").push_bind(offset);
    let rows = query
        .build_query_as::<PermissionRow>()
        .fetch_all(&mut *connection)
        .await
        .map_err(|error| {
            RepositoryError::Db(crate::error::sql_error("resource.repository", error).into())
        })?;
    rows.into_iter().map(PermissionRow::into_domain).collect()
}

fn push_permission_filter(query: &mut QueryBuilder<Postgres>, filter: &PermissionFilter) {
    let mut started = false;
    let mut push_and = |query: &mut QueryBuilder<Postgres>| {
        query.push(if started { " AND " } else { " WHERE " });
        started = true;
    };
    if let Some(scope) = filter.scope {
        push_and(query);
        query.push("r.scope = ").push_bind(scope.as_str());
    }
    if let Some(status) = filter.status {
        push_and(query);
        query.push("p.status = ").push_bind(status.as_str());
    }
    if let Some(resource_code) = filter.resource_code.as_deref() {
        push_and(query);
        query.push("r.code = ").push_bind(resource_code);
    }
    if let Some(q) = filter.q.as_deref().map(str::trim).filter(|q| !q.is_empty()) {
        push_and(query);
        let pattern = format!("%{q}%");
        query
            .push("(p.code ILIKE ")
            .push_bind(pattern.clone())
            .push(" OR p.action ILIKE ")
            .push_bind(pattern)
            .push(")");
    }
}

pub(super) async fn list_active_permissions_by_scope(
    connection: &mut PgConnection,
    scope: ResourceScope,
) -> Result<Vec<Permission>, RepositoryError> {
    let rows = sqlx::query_as::<_, PermissionRow>(
        "SELECT p.id, p.resource_id, r.code AS resource_code, r.scope, p.action, p.code, \
                p.status, p.description, p.created_at, p.updated_at \
         FROM permissions p JOIN resources r ON r.id = p.resource_id \
         WHERE p.status = 'active' AND r.status = 'active' AND r.scope = $1 ORDER BY p.id",
    )
    .bind(scope.as_str())
    .fetch_all(&mut *connection)
    .await
    .map_err(|error| {
        RepositoryError::Db(crate::error::sql_error("resource.repository", error).into())
    })?;
    rows.into_iter().map(PermissionRow::into_domain).collect()
}

fn push_order(
    query: &mut QueryBuilder<Postgres>,
    sort: &[(&'static str, bool)],
    default_columns: &[&str],
) {
    query.push(" ORDER BY ");
    for (index, (column, descending)) in sort.iter().enumerate() {
        if index > 0 {
            query.push(", ");
        }
        query.push(*column);
        query.push(if *descending { " DESC" } else { " ASC" });
    }
    if sort.is_empty() {
        for (index, column) in default_columns.iter().enumerate() {
            if index > 0 {
                query.push(", ");
            }
            query.push(*column).push(" ASC");
        }
    }
}

fn map_write_error(error: sqlx::Error) -> RepositoryError {
    let error = crate::error::sql_error("resource.repository.write", error);
    let mapped = map_known_constraints(
        error,
        &[
            ("23505", "resources_code_key", DbError::Conflict),
            ("23505", "permissions_code_key", DbError::Conflict),
            (
                "23505",
                "permissions_resource_action_key",
                DbError::Conflict,
            ),
            ("23503", "permissions_resource_fkey", DbError::Reference),
        ],
    );
    match mapped {
        DbError::Conflict => RepositoryError::Conflict,
        other => RepositoryError::Db(other),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;
    use iam_database::PgPool;

    #[sqlx::test(migrator = "crate::HISTORICAL_MIGRATOR")]
    async fn catalog_upsert_preserves_ids_and_disables_removed_definitions(pool: PgPool) {
        let now = Utc::now();
        let resource_id: SnowflakeId = "101".parse().unwrap();
        let permission_id: SnowflakeId = "201".parse().unwrap();
        {
            let mut tx = pool.begin().await.unwrap();
            let first = upsert_resource(
                &mut tx,
                resource_id,
                "iam:role",
                "Role",
                ResourceScope::Tenant,
                Some("initial"),
                now,
            )
            .await
            .unwrap();
            assert!(first.changed);
            assert_eq!(first.value.id, resource_id);
            let second = upsert_resource(
                &mut tx,
                "102".parse().unwrap(),
                "iam:role",
                "Role",
                ResourceScope::Tenant,
                Some("initial"),
                now,
            )
            .await
            .unwrap();
            assert!(!second.changed);
            assert_eq!(second.value.id, resource_id);
            let grant = upsert_permission(
                &mut tx,
                permission_id,
                resource_id,
                "read",
                "iam:role:read",
                Some("read roles"),
                now,
            )
            .await
            .unwrap();
            assert!(grant.changed);
            assert_eq!(grant.value.id, permission_id);
            assert_eq!(grant.value.resource_code, "iam:role");
            assert_eq!(grant.value.scope, ResourceScope::Tenant);
            let same = upsert_permission(
                &mut tx,
                "202".parse().unwrap(),
                resource_id,
                "read",
                "iam:role:read",
                Some("read roles"),
                now,
            )
            .await
            .unwrap();
            assert!(!same.changed);
            assert_eq!(same.value.id, permission_id);
            tx.commit().await.unwrap();
        }

        {
            let mut tx = pool.begin().await.unwrap();
            let scope_conflict = upsert_resource(
                &mut tx,
                "103".parse().unwrap(),
                "iam:role",
                "Role",
                ResourceScope::Platform,
                None,
                now,
            )
            .await;
            assert!(matches!(
                scope_conflict,
                Err(RepositoryError::ScopeConflict)
            ));
            tx.rollback().await.unwrap();
        }
        {
            let mut tx = pool.begin().await.unwrap();
            let semantic = upsert_permission(
                &mut tx,
                "203".parse().unwrap(),
                resource_id,
                "write",
                "iam:role:read",
                None,
                now,
            )
            .await;
            assert!(matches!(semantic, Err(RepositoryError::SemanticConflict)));
            tx.rollback().await.unwrap();
        }
        {
            // A different code reusing the same (resource_id, action) pair
            // hits the unique semantic constraint and maps to Conflict.
            let mut tx = pool.begin().await.unwrap();
            let collision = upsert_permission(
                &mut tx,
                "204".parse().unwrap(),
                resource_id,
                "read",
                "iam:role:read2",
                None,
                now,
            )
            .await;
            assert!(matches!(collision, Err(RepositoryError::Conflict)));
            tx.rollback().await.unwrap();
        }

        let mut tx = pool.begin().await.unwrap();
        assert_eq!(
            disable_missing_permissions(&mut tx, &[], now)
                .await
                .unwrap(),
            vec![
                find_permission_by_code(&mut tx, "iam:role:read")
                    .await
                    .unwrap()
                    .unwrap()
            ]
        );
        assert!(
            find_active_permission_by_code(&mut tx, "iam:role:read")
                .await
                .unwrap()
                .is_none()
        );
        assert_eq!(
            disable_missing_resources(&mut tx, &[], now)
                .await
                .unwrap()
                .len(),
            1
        );
        let scoped = list_active_permissions_by_scope(&mut tx, ResourceScope::Tenant)
            .await
            .unwrap();
        assert!(scoped.is_empty());
        tx.commit().await.unwrap();

        {
            let mut tx = pool.begin().await.unwrap();
            upsert_resource(
                &mut tx,
                "999".parse().unwrap(),
                "rollback:item",
                "Rollback",
                ResourceScope::Tenant,
                None,
                now,
            )
            .await
            .unwrap();
            tx.rollback().await.unwrap();
        }

        let mut connection = pool.acquire().await.unwrap();
        assert!(
            find_resource_by_id(&mut connection, "999".parse().unwrap())
                .await
                .unwrap()
                .is_none()
        );
        let disabled = find_resource_by_id(&mut connection, resource_id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(disabled.status, ResourceStatus::Disabled);
    }

    #[sqlx::test(migrator = "crate::HISTORICAL_MIGRATOR")]
    async fn catalog_listing_filters_in_sql_and_rolls_back(pool: PgPool) {
        let mut tx = pool.begin().await.unwrap();
        let now = Utc::now();
        let resource: SnowflakeId = "101".parse().unwrap();
        upsert_resource(
            &mut tx,
            resource,
            "iam:role",
            "Role",
            ResourceScope::Tenant,
            None,
            now,
        )
        .await
        .unwrap();
        upsert_resource(
            &mut tx,
            "102".parse().unwrap(),
            "platform:tenant",
            "Tenant",
            ResourceScope::Platform,
            None,
            now,
        )
        .await
        .unwrap();
        upsert_permission(
            &mut tx,
            "201".parse().unwrap(),
            resource,
            "read",
            "iam:role:read",
            None,
            now,
        )
        .await
        .unwrap();
        let filter = ResourceFilter {
            scope: Some(ResourceScope::Platform),
            status: Some(ResourceStatus::Active),
            q: Some("ten".into()),
        };
        assert_eq!(count_resources(&mut tx, &filter).await.unwrap(), 1);
        let rows = page_resources(&mut tx, &filter, &[("code", true), ("id", false)], 10, 0)
            .await
            .unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].code, "platform:tenant");
        let permission_filter = PermissionFilter {
            scope: Some(ResourceScope::Tenant),
            status: Some(PermissionStatus::Active),
            resource_code: Some("iam:role".into()),
            q: None,
        };
        let permissions = page_permissions(
            &mut tx,
            &permission_filter,
            &[("p.code", false), ("p.id", false)],
            10,
            0,
        )
        .await
        .unwrap();
        assert_eq!(permissions.len(), 1);
        assert_eq!(permissions[0].code, "iam:role:read");
        tx.rollback().await.unwrap();
    }
}

#[allow(clippy::items_after_test_module)]
impl ResourceRepository for PgConnection {
    async fn upsert_resource(
        &mut self,
        id: SnowflakeId,
        code: &str,
        name: &str,
        scope: ResourceScope,
        description: Option<&str>,
        now: DateTime<Utc>,
    ) -> Result<UpsertOutcome<Resource>, ResourceError> {
        self::upsert_resource(self, id, code, name, scope, description, now)
            .await
            .map_err(Into::into)
    }

    async fn disable_missing_resources(
        &mut self,
        keep_codes: &[String],
        now: DateTime<Utc>,
    ) -> Result<Vec<Resource>, ResourceError> {
        self::disable_missing_resources(self, keep_codes, now)
            .await
            .map_err(Into::into)
    }

    async fn count_resources(&mut self, filter: &ResourceFilter) -> Result<u64, ResourceError> {
        self::count_resources(self, filter)
            .await
            .map_err(Into::into)
    }

    async fn page_resources(
        &mut self,
        filter: &ResourceFilter,
        sort: &[(&'static str, bool)],
        limit: i64,
        offset: i64,
    ) -> Result<Vec<Resource>, ResourceError> {
        self::page_resources(self, filter, sort, limit, offset)
            .await
            .map_err(Into::into)
    }

    #[cfg(test)]
    async fn find_permission_by_code(
        &mut self,
        code: &str,
    ) -> Result<Option<Permission>, ResourceError> {
        self::find_permission_by_code(self, code)
            .await
            .map_err(Into::into)
    }

    async fn find_permission_by_id(
        &mut self,
        id: SnowflakeId,
    ) -> Result<Option<Permission>, ResourceError> {
        self::find_permission_by_id(self, id)
            .await
            .map_err(Into::into)
    }

    #[cfg(test)]
    async fn find_active_permission_by_id(
        &mut self,
        id: SnowflakeId,
    ) -> Result<Option<Permission>, ResourceError> {
        self::find_active_permission_by_id(self, id)
            .await
            .map_err(Into::into)
    }

    async fn find_active_permission_by_code(
        &mut self,
        code: &str,
    ) -> Result<Option<Permission>, ResourceError> {
        self::find_active_permission_by_code(self, code)
            .await
            .map_err(Into::into)
    }

    async fn find_active_permissions_by_codes(
        &mut self,
        codes: &[&str],
    ) -> Result<Vec<Permission>, ResourceError> {
        self::find_active_permissions_by_codes(self, codes)
            .await
            .map_err(Into::into)
    }

    async fn upsert_permission(
        &mut self,
        id: SnowflakeId,
        resource_id: SnowflakeId,
        action: &str,
        code: &str,
        description: Option<&str>,
        now: DateTime<Utc>,
    ) -> Result<UpsertOutcome<Permission>, ResourceError> {
        self::upsert_permission(self, id, resource_id, action, code, description, now)
            .await
            .map_err(Into::into)
    }

    async fn disable_missing_permissions(
        &mut self,
        keep_codes: &[String],
        now: DateTime<Utc>,
    ) -> Result<Vec<Permission>, ResourceError> {
        self::disable_missing_permissions(self, keep_codes, now)
            .await
            .map_err(Into::into)
    }

    async fn count_permissions(&mut self, filter: &PermissionFilter) -> Result<u64, ResourceError> {
        self::count_permissions(self, filter)
            .await
            .map_err(Into::into)
    }

    async fn page_permissions(
        &mut self,
        filter: &PermissionFilter,
        sort: &[(&'static str, bool)],
        limit: i64,
        offset: i64,
    ) -> Result<Vec<Permission>, ResourceError> {
        self::page_permissions(self, filter, sort, limit, offset)
            .await
            .map_err(Into::into)
    }

    async fn list_active_permissions_by_scope(
        &mut self,
        scope: ResourceScope,
    ) -> Result<Vec<Permission>, ResourceError> {
        self::list_active_permissions_by_scope(self, scope)
            .await
            .map_err(Into::into)
    }
}
