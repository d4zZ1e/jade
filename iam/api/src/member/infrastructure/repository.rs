use crate::member::domain::error::MemberError;
use crate::member::domain::repository::MemberRepository;
use crate::member::domain::{Member, MemberFilter, MemberStatus};
use chrono::{DateTime, Utc};
use iam_database::{DbError, PgConnection, map_known_constraints};
use iam_http::SnowflakeId;
use sqlx::{FromRow, Postgres, QueryBuilder};

#[derive(Debug)]
pub(super) enum RepositoryError {
    AlreadyExists,
    Database,
}

impl From<RepositoryError> for MemberError {
    fn from(error: RepositoryError) -> Self {
        match error {
            RepositoryError::AlreadyExists => Self::AlreadyExists,
            RepositoryError::Database => Self::Internal,
        }
    }
}

#[derive(Debug, FromRow)]
struct MemberRow {
    id: i64,
    tenant_id: i64,
    user_id: i64,
    status: String,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl MemberRow {
    fn into_domain(self) -> Result<Member, RepositoryError> {
        let status = MemberStatus::parse(&self.status).ok_or(RepositoryError::Database)?;
        Ok(Member {
            id: SnowflakeId::try_from(self.id).map_err(|_| {
                crate::error::internal("member.repository.convert");
                RepositoryError::Database
            })?,
            tenant_id: SnowflakeId::try_from(self.tenant_id).map_err(|_| {
                crate::error::internal("member.repository.convert");
                RepositoryError::Database
            })?,
            user_id: SnowflakeId::try_from(self.user_id).map_err(|_| {
                crate::error::internal("member.repository.convert");
                RepositoryError::Database
            })?,
            status,
            created_at: self.created_at,
            updated_at: self.updated_at,
        })
    }
}

pub(super) async fn find_by_id(
    connection: &mut PgConnection,
    tenant_id: SnowflakeId,
    member_id: SnowflakeId,
) -> Result<Option<Member>, RepositoryError> {
    let row = sqlx::query_as!(
        MemberRow,
        r#"SELECT id, tenant_id, user_id, status, created_at, updated_at
           FROM tenant_members WHERE tenant_id = $1 AND id = $2"#,
        tenant_id.get(),
        member_id.get()
    )
    .fetch_optional(&mut *connection)
    .await
    .map_err(|error| {
        crate::error::sql_error("member.repository", error);
        RepositoryError::Database
    })?;
    row.map(MemberRow::into_domain).transpose()
}

pub(super) async fn lock_by_id(
    connection: &mut PgConnection,
    tenant_id: SnowflakeId,
    member_id: SnowflakeId,
) -> Result<Option<Member>, RepositoryError> {
    let row = sqlx::query_as!(
        MemberRow,
        r#"SELECT id, tenant_id, user_id, status, created_at, updated_at
           FROM tenant_members WHERE tenant_id = $1 AND id = $2 FOR UPDATE"#,
        tenant_id.get(),
        member_id.get()
    )
    .fetch_optional(&mut *connection)
    .await
    .map_err(|error| {
        crate::error::sql_error("member.repository", error);
        RepositoryError::Database
    })?;
    row.map(MemberRow::into_domain).transpose()
}

pub(super) async fn lock_by_tenant_user(
    connection: &mut PgConnection,
    tenant_id: SnowflakeId,
    user_id: SnowflakeId,
) -> Result<Option<Member>, RepositoryError> {
    let row = sqlx::query_as::<_, MemberRow>(
        "SELECT id, tenant_id, user_id, status, created_at, updated_at \
         FROM tenant_members WHERE tenant_id = $1 AND user_id = $2 FOR UPDATE",
    )
    .bind(tenant_id.get())
    .bind(user_id.get())
    .fetch_optional(&mut *connection)
    .await
    .map_err(|error| {
        crate::error::sql_error("member.repository", error);
        RepositoryError::Database
    })?;
    row.map(MemberRow::into_domain).transpose()
}

pub(super) async fn tenant_exists(
    connection: &mut PgConnection,
    tenant_id: SnowflakeId,
) -> Result<bool, RepositoryError> {
    sqlx::query_scalar::<_, bool>("SELECT EXISTS (SELECT 1 FROM tenants WHERE id = $1)")
        .bind(tenant_id.get())
        .fetch_one(&mut *connection)
        .await
        .map_err(|error| {
            crate::error::sql_error("member.repository", error);
            RepositoryError::Database
        })
}

pub(super) async fn resolve_active_membership(
    connection: &mut PgConnection,
    tenant_id: SnowflakeId,
    user_id: SnowflakeId,
    require_active_user: bool,
) -> Result<Option<SnowflakeId>, RepositoryError> {
    let id = sqlx::query_scalar::<_, i64>(
        r#"SELECT tm.id
           FROM tenant_members tm
           JOIN tenants t ON t.id = tm.tenant_id
           JOIN users u ON u.id = tm.user_id
           WHERE tm.tenant_id = $1
             AND tm.user_id = $2
             AND tm.status = 'active'
             AND t.status = 'active'
             AND (NOT $3 OR u.status = 'active')"#,
    )
    .bind(tenant_id.get())
    .bind(user_id.get())
    .bind(require_active_user)
    .fetch_optional(&mut *connection)
    .await
    .map_err(|error| {
        crate::error::sql_error("member.repository", error);
        RepositoryError::Database
    })?;
    id.map(|id| {
        SnowflakeId::try_from(id).map_err(|_| {
            crate::error::internal("member.repository.convert");
            RepositoryError::Database
        })
    })
    .transpose()
}

pub(super) async fn insert(
    connection: &mut PgConnection,
    id: SnowflakeId,
    tenant_id: SnowflakeId,
    user_id: SnowflakeId,
    status: MemberStatus,
    now: DateTime<Utc>,
) -> Result<Member, RepositoryError> {
    let row = sqlx::query_as!(
        MemberRow,
        r#"INSERT INTO tenant_members
               (id, tenant_id, user_id, status, created_at, updated_at)
           VALUES ($1, $2, $3, $4, $5, $5)
           RETURNING id, tenant_id, user_id, status, created_at, updated_at"#,
        id.get(),
        tenant_id.get(),
        user_id.get(),
        status.as_str(),
        now
    )
    .fetch_one(&mut *connection)
    .await
    .map_err(map_write_error)?;
    row.into_domain()
}

pub(super) async fn update_status(
    connection: &mut PgConnection,
    tenant_id: SnowflakeId,
    member_id: SnowflakeId,
    status: MemberStatus,
    updated_at: DateTime<Utc>,
) -> Result<Option<Member>, RepositoryError> {
    let row = sqlx::query_as!(
        MemberRow,
        r#"UPDATE tenant_members
           SET status = $3, updated_at = $4
           WHERE tenant_id = $1 AND id = $2
           RETURNING id, tenant_id, user_id, status, created_at, updated_at"#,
        tenant_id.get(),
        member_id.get(),
        status.as_str(),
        updated_at
    )
    .fetch_optional(&mut *connection)
    .await
    .map_err(map_write_error)?;
    row.map(MemberRow::into_domain).transpose()
}

pub(super) async fn count(
    connection: &mut PgConnection,
    tenant_id: SnowflakeId,
    filter: MemberFilter,
) -> Result<u64, RepositoryError> {
    let mut query: QueryBuilder<Postgres> =
        QueryBuilder::new("SELECT count(*) FROM tenant_members");
    push_scope_and_filter(&mut query, tenant_id, filter);
    let count: i64 = query
        .build_query_scalar()
        .fetch_one(&mut *connection)
        .await
        .map_err(|error| {
            crate::error::sql_error("member.repository", error);
            RepositoryError::Database
        })?;
    u64::try_from(count).map_err(|_| {
        crate::error::internal("member.repository.convert");
        RepositoryError::Database
    })
}

pub(super) async fn page(
    connection: &mut PgConnection,
    tenant_id: SnowflakeId,
    filter: MemberFilter,
    sort: &[(&'static str, bool)],
    limit: i64,
    offset: i64,
) -> Result<Vec<Member>, RepositoryError> {
    let mut query: QueryBuilder<Postgres> = QueryBuilder::new(
        "SELECT id, tenant_id, user_id, status, created_at, updated_at FROM tenant_members",
    );
    push_scope_and_filter(&mut query, tenant_id, filter);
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
        .build_query_as::<MemberRow>()
        .fetch_all(&mut *connection)
        .await
        .map_err(|error| {
            crate::error::sql_error("member.repository", error);
            RepositoryError::Database
        })?;
    rows.into_iter().map(MemberRow::into_domain).collect()
}

fn push_scope_and_filter(
    query: &mut QueryBuilder<Postgres>,
    tenant_id: SnowflakeId,
    filter: MemberFilter,
) {
    query.push(" WHERE tenant_id = ").push_bind(tenant_id.get());
    if let Some(status) = filter.status {
        query.push(" AND status = ").push_bind(status.as_str());
    }
}

fn map_write_error(error: sqlx::Error) -> RepositoryError {
    let error = crate::error::sql_error("member.repository.write", error);
    let constraint = match &error {
        sqlx::Error::Database(database) => database.constraint().map(str::to_owned),
        _ => None,
    };
    let mapped = map_known_constraints(
        error,
        &[("23505", "tenant_members_tenant_user_key", DbError::Conflict)],
    );
    if mapped == DbError::Conflict
        && constraint.as_deref() == Some("tenant_members_tenant_user_key")
    {
        return RepositoryError::AlreadyExists;
    }
    let _ = mapped;
    RepositoryError::Database
}

impl MemberRepository for PgConnection {
    async fn find_by_id(
        &mut self,
        tenant_id: SnowflakeId,
        member_id: SnowflakeId,
    ) -> Result<Option<Member>, MemberError> {
        self::find_by_id(self, tenant_id, member_id)
            .await
            .map_err(Into::into)
    }

    async fn lock_by_id(
        &mut self,
        tenant_id: SnowflakeId,
        member_id: SnowflakeId,
    ) -> Result<Option<Member>, MemberError> {
        self::lock_by_id(self, tenant_id, member_id)
            .await
            .map_err(Into::into)
    }

    async fn lock_by_tenant_user(
        &mut self,
        tenant_id: SnowflakeId,
        user_id: SnowflakeId,
    ) -> Result<Option<Member>, MemberError> {
        self::lock_by_tenant_user(self, tenant_id, user_id)
            .await
            .map_err(Into::into)
    }

    async fn tenant_exists(&mut self, tenant_id: SnowflakeId) -> Result<bool, MemberError> {
        self::tenant_exists(self, tenant_id)
            .await
            .map_err(Into::into)
    }

    async fn resolve_active_membership(
        &mut self,
        tenant_id: SnowflakeId,
        user_id: SnowflakeId,
        require_active_user: bool,
    ) -> Result<Option<SnowflakeId>, MemberError> {
        self::resolve_active_membership(self, tenant_id, user_id, require_active_user)
            .await
            .map_err(Into::into)
    }

    async fn insert(
        &mut self,
        id: SnowflakeId,
        tenant_id: SnowflakeId,
        user_id: SnowflakeId,
        status: MemberStatus,
        now: DateTime<Utc>,
    ) -> Result<Member, MemberError> {
        self::insert(self, id, tenant_id, user_id, status, now)
            .await
            .map_err(Into::into)
    }

    async fn update_status(
        &mut self,
        tenant_id: SnowflakeId,
        member_id: SnowflakeId,
        status: MemberStatus,
        updated_at: DateTime<Utc>,
    ) -> Result<Option<Member>, MemberError> {
        self::update_status(self, tenant_id, member_id, status, updated_at)
            .await
            .map_err(Into::into)
    }

    async fn count(
        &mut self,
        tenant_id: SnowflakeId,
        filter: MemberFilter,
    ) -> Result<u64, MemberError> {
        self::count(self, tenant_id, filter)
            .await
            .map_err(Into::into)
    }

    async fn page(
        &mut self,
        tenant_id: SnowflakeId,
        filter: MemberFilter,
        sort: &[(&'static str, bool)],
        limit: i64,
        offset: i64,
    ) -> Result<Vec<Member>, MemberError> {
        self::page(self, tenant_id, filter, sort, limit, offset)
            .await
            .map_err(Into::into)
    }
}
