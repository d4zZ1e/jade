use crate::tenant::domain::error::TenantError;
use crate::tenant::domain::repository::TenantRepository;
use crate::tenant::domain::{Tenant, TenantFilter, TenantStatus};
use chrono::{DateTime, Utc};
use iam_database::{DbError, PgConnection, map_known_constraints};
use iam_http::SnowflakeId;
use sqlx::{FromRow, Postgres, QueryBuilder};

#[derive(Debug)]
pub(super) enum RepositoryError {
    CodeConflict,
    Db(DbError),
}

impl From<RepositoryError> for TenantError {
    fn from(error: RepositoryError) -> Self {
        match error {
            RepositoryError::CodeConflict => Self::CodeConflict,
            RepositoryError::Db(DbError::Unavailable) => Self::Internal,
            RepositoryError::Db(_) => Self::Internal,
        }
    }
}

#[derive(Debug, FromRow)]
struct TenantRow {
    id: i64,
    code: String,
    name: String,
    status: String,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl TenantRow {
    fn into_domain(self) -> Result<Tenant, RepositoryError> {
        let status =
            TenantStatus::parse(&self.status).ok_or(RepositoryError::Db(DbError::Internal))?;
        Ok(Tenant {
            id: SnowflakeId::try_from(self.id)
                .map_err(|_| RepositoryError::Db(DbError::Internal))?,
            code: self.code,
            name: self.name,
            status,
            created_at: self.created_at,
            updated_at: self.updated_at,
        })
    }
}

pub(super) async fn find_by_id(
    connection: &mut PgConnection,
    id: SnowflakeId,
) -> Result<Option<Tenant>, RepositoryError> {
    let row = sqlx::query_as!(
        TenantRow,
        r#"SELECT id, code, name, status, created_at, updated_at
           FROM tenants WHERE id = $1"#,
        id.get()
    )
    .fetch_optional(&mut *connection)
    .await
    .map_err(|error| {
        RepositoryError::Db(crate::error::sql_error("tenant.repository", error).into())
    })?;
    row.map(TenantRow::into_domain).transpose()
}

pub(super) async fn lock_by_id(
    connection: &mut PgConnection,
    id: SnowflakeId,
) -> Result<Option<Tenant>, RepositoryError> {
    let row = sqlx::query_as!(
        TenantRow,
        r#"SELECT id, code, name, status, created_at, updated_at
           FROM tenants WHERE id = $1 FOR UPDATE"#,
        id.get()
    )
    .fetch_optional(&mut *connection)
    .await
    .map_err(|error| {
        RepositoryError::Db(crate::error::sql_error("tenant.repository", error).into())
    })?;
    row.map(TenantRow::into_domain).transpose()
}

pub(super) async fn insert(
    connection: &mut PgConnection,
    id: SnowflakeId,
    code: &str,
    name: &str,
    status: TenantStatus,
    now: DateTime<Utc>,
) -> Result<Tenant, RepositoryError> {
    let row = sqlx::query_as!(
        TenantRow,
        r#"INSERT INTO tenants (id, code, name, status, created_at, updated_at)
           VALUES ($1, $2, $3, $4, $5, $5)
           RETURNING id, code, name, status, created_at, updated_at"#,
        id.get(),
        code,
        name,
        status.as_str(),
        now
    )
    .fetch_one(&mut *connection)
    .await
    .map_err(map_write_error)?;
    row.into_domain()
}

pub(super) async fn update(
    connection: &mut PgConnection,
    id: SnowflakeId,
    name: &str,
    status: TenantStatus,
    updated_at: DateTime<Utc>,
) -> Result<Option<Tenant>, RepositoryError> {
    let row = sqlx::query_as!(
        TenantRow,
        r#"UPDATE tenants
           SET name = $2, status = $3, updated_at = $4
           WHERE id = $1
           RETURNING id, code, name, status, created_at, updated_at"#,
        id.get(),
        name,
        status.as_str(),
        updated_at
    )
    .fetch_optional(&mut *connection)
    .await
    .map_err(map_write_error)?;
    row.map(TenantRow::into_domain).transpose()
}

pub(super) async fn count(
    connection: &mut PgConnection,
    filter: TenantFilter,
) -> Result<u64, RepositoryError> {
    let mut query: QueryBuilder<Postgres> = QueryBuilder::new("SELECT count(*) FROM tenants");
    push_filter(&mut query, filter);
    let count: i64 = query
        .build_query_scalar()
        .fetch_one(&mut *connection)
        .await
        .map_err(|error| {
            RepositoryError::Db(crate::error::sql_error("tenant.repository", error).into())
        })?;
    u64::try_from(count).map_err(|_| RepositoryError::Db(DbError::Internal))
}

pub(super) async fn list_ids(
    connection: &mut PgConnection,
) -> Result<Vec<SnowflakeId>, RepositoryError> {
    let rows: Vec<i64> = sqlx::query_scalar("SELECT id FROM tenants ORDER BY id")
        .fetch_all(&mut *connection)
        .await
        .map_err(|error| {
            RepositoryError::Db(crate::error::sql_error("tenant.repository", error).into())
        })?;
    rows.into_iter()
        .map(|id| SnowflakeId::try_from(id).map_err(|_| RepositoryError::Db(DbError::Internal)))
        .collect()
}

pub(super) async fn page(
    connection: &mut PgConnection,
    filter: TenantFilter,
    sort: &[(&'static str, bool)],
    limit: i64,
    offset: i64,
) -> Result<Vec<Tenant>, RepositoryError> {
    let mut query: QueryBuilder<Postgres> =
        QueryBuilder::new("SELECT id, code, name, status, created_at, updated_at FROM tenants");
    push_filter(&mut query, filter);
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
        .build_query_as::<TenantRow>()
        .fetch_all(&mut *connection)
        .await
        .map_err(|error| {
            RepositoryError::Db(crate::error::sql_error("tenant.repository", error).into())
        })?;
    rows.into_iter().map(TenantRow::into_domain).collect()
}

fn push_filter(query: &mut QueryBuilder<Postgres>, filter: TenantFilter) {
    if let Some(status) = filter.status {
        query.push(" WHERE status = ").push_bind(status.as_str());
    }
}

fn map_write_error(error: sqlx::Error) -> RepositoryError {
    let error = crate::error::sql_error("tenant.repository.write", error);
    let constraint = match &error {
        sqlx::Error::Database(database) => database.constraint().map(str::to_owned),
        _ => None,
    };
    let mapped = map_known_constraints(error, &[("23505", "tenants_code_key", DbError::Conflict)]);
    if mapped == DbError::Conflict && constraint.as_deref() == Some("tenants_code_key") {
        return RepositoryError::CodeConflict;
    }
    RepositoryError::Db(mapped)
}

impl TenantRepository for PgConnection {
    async fn find_by_id(&mut self, id: SnowflakeId) -> Result<Option<Tenant>, TenantError> {
        self::find_by_id(self, id).await.map_err(Into::into)
    }

    async fn lock_by_id(&mut self, id: SnowflakeId) -> Result<Option<Tenant>, TenantError> {
        self::lock_by_id(self, id).await.map_err(Into::into)
    }

    async fn insert(
        &mut self,
        id: SnowflakeId,
        code: &str,
        name: &str,
        status: TenantStatus,
        now: DateTime<Utc>,
    ) -> Result<Tenant, TenantError> {
        self::insert(self, id, code, name, status, now)
            .await
            .map_err(Into::into)
    }

    async fn update(
        &mut self,
        id: SnowflakeId,
        name: &str,
        status: TenantStatus,
        updated_at: DateTime<Utc>,
    ) -> Result<Option<Tenant>, TenantError> {
        self::update(self, id, name, status, updated_at)
            .await
            .map_err(Into::into)
    }

    async fn count(&mut self, filter: TenantFilter) -> Result<u64, TenantError> {
        self::count(self, filter).await.map_err(Into::into)
    }

    async fn list_ids(&mut self) -> Result<Vec<SnowflakeId>, TenantError> {
        self::list_ids(self).await.map_err(Into::into)
    }

    async fn page(
        &mut self,
        filter: TenantFilter,
        sort: &[(&'static str, bool)],
        limit: i64,
        offset: i64,
    ) -> Result<Vec<Tenant>, TenantError> {
        self::page(self, filter, sort, limit, offset)
            .await
            .map_err(Into::into)
    }
}
