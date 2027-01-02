use crate::user::domain::error::UserError;
use crate::user::domain::repository::UserRepository;
use crate::user::domain::{User, UserFilter, UserStatus};
use chrono::{DateTime, Utc};
use iam_database::{DbError, PgConnection, map_known_constraints};
use iam_http::SnowflakeId;
use sqlx::{FromRow, Postgres, QueryBuilder};

#[derive(Debug)]
pub(super) enum RepositoryError {
    UsernameConflict,
    EmailConflict,
    Db(DbError),
}

impl From<RepositoryError> for UserError {
    fn from(error: RepositoryError) -> Self {
        match error {
            RepositoryError::UsernameConflict => Self::UsernameConflict,
            RepositoryError::EmailConflict => Self::EmailConflict,
            RepositoryError::Db(DbError::Unavailable) => Self::Internal,
            RepositoryError::Db(_) => Self::Internal,
        }
    }
}

#[derive(Debug, FromRow)]
struct UserRow {
    id: i64,
    username: String,
    email: String,
    display_name: Option<String>,
    status: String,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl UserRow {
    fn into_domain(self) -> Result<User, RepositoryError> {
        let status =
            UserStatus::parse(&self.status).ok_or(RepositoryError::Db(DbError::Internal))?;
        Ok(User {
            id: SnowflakeId::try_from(self.id)
                .map_err(|_| RepositoryError::Db(DbError::Internal))?,
            username: self.username,
            email: self.email,
            display_name: self.display_name,
            status,
            created_at: self.created_at,
            updated_at: self.updated_at,
        })
    }
}

pub(super) async fn find_by_id(
    connection: &mut PgConnection,
    id: SnowflakeId,
) -> Result<Option<User>, RepositoryError> {
    let row = sqlx::query_as!(
        UserRow,
        r#"SELECT id, username, email, display_name, status, created_at, updated_at
           FROM users WHERE id = $1"#,
        id.get()
    )
    .fetch_optional(&mut *connection)
    .await
    .map_err(|error| {
        RepositoryError::Db(crate::error::sql_error("user.repository", error).into())
    })?;
    row.map(UserRow::into_domain).transpose()
}

pub(super) async fn find_by_username(
    connection: &mut PgConnection,
    username: &str,
) -> Result<Option<User>, RepositoryError> {
    let row = sqlx::query_as!(
        UserRow,
        r#"SELECT id, username, email, display_name, status, created_at, updated_at
           FROM users WHERE username = $1"#,
        username
    )
    .fetch_optional(&mut *connection)
    .await
    .map_err(|error| {
        RepositoryError::Db(crate::error::sql_error("user.repository", error).into())
    })?;
    row.map(UserRow::into_domain).transpose()
}

pub(super) async fn lock_by_id(
    connection: &mut PgConnection,
    id: SnowflakeId,
) -> Result<Option<User>, RepositoryError> {
    let row = sqlx::query_as!(
        UserRow,
        r#"SELECT id, username, email, display_name, status, created_at, updated_at
           FROM users WHERE id = $1 FOR UPDATE"#,
        id.get()
    )
    .fetch_optional(&mut *connection)
    .await
    .map_err(|error| {
        RepositoryError::Db(crate::error::sql_error("user.repository", error).into())
    })?;
    row.map(UserRow::into_domain).transpose()
}

pub(super) async fn insert(
    connection: &mut PgConnection,
    id: SnowflakeId,
    username: &str,
    email: &str,
    display_name: Option<&str>,
    status: UserStatus,
    now: DateTime<Utc>,
) -> Result<User, RepositoryError> {
    let row = sqlx::query_as!(
        UserRow,
        r#"INSERT INTO users
               (id, username, email, display_name, status, created_at, updated_at)
           VALUES ($1, $2, $3, $4, $5, $6, $6)
           RETURNING id, username, email, display_name, status, created_at, updated_at"#,
        id.get(),
        username,
        email,
        display_name,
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
    email: &str,
    display_name: Option<&str>,
    status: UserStatus,
    updated_at: DateTime<Utc>,
) -> Result<Option<User>, RepositoryError> {
    let row = sqlx::query_as!(
        UserRow,
        r#"UPDATE users
           SET email = $2, display_name = $3, status = $4, updated_at = $5
           WHERE id = $1
           RETURNING id, username, email, display_name, status, created_at, updated_at"#,
        id.get(),
        email,
        display_name,
        status.as_str(),
        updated_at
    )
    .fetch_optional(&mut *connection)
    .await
    .map_err(map_write_error)?;
    row.map(UserRow::into_domain).transpose()
}

pub(super) async fn count(
    connection: &mut PgConnection,
    filter: UserFilter,
) -> Result<u64, RepositoryError> {
    let mut query: QueryBuilder<Postgres> = QueryBuilder::new("SELECT count(*) FROM users");
    push_filter(&mut query, filter);
    let count: i64 = query
        .build_query_scalar()
        .fetch_one(&mut *connection)
        .await
        .map_err(|error| {
            RepositoryError::Db(crate::error::sql_error("user.repository", error).into())
        })?;
    u64::try_from(count).map_err(|_| RepositoryError::Db(DbError::Internal))
}

pub(super) async fn page(
    connection: &mut PgConnection,
    filter: UserFilter,
    sort: &[(&'static str, bool)],
    limit: i64,
    offset: i64,
) -> Result<Vec<User>, RepositoryError> {
    let mut query: QueryBuilder<Postgres> = QueryBuilder::new(
        "SELECT id, username, email, display_name, status, created_at, updated_at FROM users",
    );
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
        .build_query_as::<UserRow>()
        .fetch_all(&mut *connection)
        .await
        .map_err(|error| {
            RepositoryError::Db(crate::error::sql_error("user.repository", error).into())
        })?;
    rows.into_iter().map(UserRow::into_domain).collect()
}

fn push_filter(query: &mut QueryBuilder<Postgres>, filter: UserFilter) {
    if let Some(status) = filter.status {
        query.push(" WHERE status = ").push_bind(status.as_str());
    }
}

fn map_write_error(error: sqlx::Error) -> RepositoryError {
    let error = crate::error::sql_error("user.repository.write", error);
    let constraint = match &error {
        sqlx::Error::Database(database) => database.constraint().map(str::to_owned),
        _ => None,
    };
    let mapped = map_known_constraints(
        error,
        &[
            ("23505", "users_username_key", DbError::Conflict),
            ("23505", "users_email_key", DbError::Conflict),
        ],
    );
    if mapped == DbError::Conflict {
        return match constraint.as_deref() {
            Some("users_username_key") => RepositoryError::UsernameConflict,
            Some("users_email_key") => RepositoryError::EmailConflict,
            _ => RepositoryError::Db(DbError::Conflict),
        };
    }
    RepositoryError::Db(mapped)
}

impl UserRepository for PgConnection {
    async fn find_by_id(&mut self, id: SnowflakeId) -> Result<Option<User>, UserError> {
        self::find_by_id(self, id).await.map_err(Into::into)
    }

    async fn find_by_username(&mut self, username: &str) -> Result<Option<User>, UserError> {
        self::find_by_username(self, username)
            .await
            .map_err(Into::into)
    }

    async fn lock_by_id(&mut self, id: SnowflakeId) -> Result<Option<User>, UserError> {
        self::lock_by_id(self, id).await.map_err(Into::into)
    }

    async fn insert(
        &mut self,
        id: SnowflakeId,
        username: &str,
        email: &str,
        display_name: Option<&str>,
        status: UserStatus,
        now: DateTime<Utc>,
    ) -> Result<User, UserError> {
        self::insert(self, id, username, email, display_name, status, now)
            .await
            .map_err(Into::into)
    }

    async fn update(
        &mut self,
        id: SnowflakeId,
        email: &str,
        display_name: Option<&str>,
        status: UserStatus,
        updated_at: DateTime<Utc>,
    ) -> Result<Option<User>, UserError> {
        self::update(self, id, email, display_name, status, updated_at)
            .await
            .map_err(Into::into)
    }

    async fn count(&mut self, filter: UserFilter) -> Result<u64, UserError> {
        self::count(self, filter).await.map_err(Into::into)
    }

    async fn page(
        &mut self,
        filter: UserFilter,
        sort: &[(&'static str, bool)],
        limit: i64,
        offset: i64,
    ) -> Result<Vec<User>, UserError> {
        self::page(self, filter, sort, limit, offset)
            .await
            .map_err(Into::into)
    }
}
