use crate::credential::domain::error::CredentialError;
use crate::credential::domain::repository::CredentialRepository;
use crate::credential::domain::{CredentialType, StoredCredential};
use chrono::{DateTime, Utc};
use iam_database::{DbError, PgConnection, map_known_constraints};
use iam_http::SnowflakeId;
use sqlx::FromRow;

#[derive(Debug)]
pub(super) enum RepositoryError {
    Db(DbError),
}

impl From<RepositoryError> for CredentialError {
    fn from(error: RepositoryError) -> Self {
        match error {
            RepositoryError::Db(
                DbError::Conflict
                | DbError::Reference
                | DbError::Unavailable
                | DbError::Internal
                | DbError::Migration
                | DbError::Configuration,
            ) => Self::Internal,
        }
    }
}

#[derive(FromRow)]
struct CredentialRow {
    id: i64,
    user_id: i64,
    credential_type: String,
    credential_hash: String,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl CredentialRow {
    fn into_domain(self) -> Result<StoredCredential, RepositoryError> {
        let credential_type = CredentialType::parse(&self.credential_type)
            .ok_or(RepositoryError::Db(DbError::Internal))?;
        Ok(StoredCredential {
            id: SnowflakeId::try_from(self.id)
                .map_err(|_| RepositoryError::Db(DbError::Internal))?,
            user_id: SnowflakeId::try_from(self.user_id)
                .map_err(|_| RepositoryError::Db(DbError::Internal))?,
            credential_type,
            credential_hash: self.credential_hash,
            created_at: self.created_at,
            updated_at: self.updated_at,
        })
    }
}

pub(super) async fn find_by_user_and_type(
    connection: &mut PgConnection,
    user_id: SnowflakeId,
    credential_type: CredentialType,
) -> Result<Option<StoredCredential>, RepositoryError> {
    let row = sqlx::query_as!(
        CredentialRow,
        r#"SELECT id, user_id, credential_type, credential_hash, created_at, updated_at
           FROM user_credentials
           WHERE user_id = $1 AND credential_type = $2"#,
        user_id.get(),
        credential_type.as_str()
    )
    .fetch_optional(&mut *connection)
    .await
    .map_err(|error| {
        RepositoryError::Db(crate::error::sql_error("credential.repository", error).into())
    })?;
    row.map(CredentialRow::into_domain).transpose()
}

pub(super) async fn insert(
    connection: &mut PgConnection,
    id: SnowflakeId,
    user_id: SnowflakeId,
    credential_type: CredentialType,
    credential_hash: &str,
    now: DateTime<Utc>,
) -> Result<StoredCredential, RepositoryError> {
    let row = sqlx::query_as!(
        CredentialRow,
        r#"INSERT INTO user_credentials
               (id, user_id, credential_type, credential_hash, created_at, updated_at)
           VALUES ($1, $2, $3, $4, $5, $5)
           RETURNING id, user_id, credential_type, credential_hash, created_at, updated_at"#,
        id.get(),
        user_id.get(),
        credential_type.as_str(),
        credential_hash,
        now
    )
    .fetch_one(&mut *connection)
    .await
    .map_err(map_write_error)?;
    row.into_domain()
}

pub(super) async fn update_hash(
    connection: &mut PgConnection,
    id: SnowflakeId,
    user_id: SnowflakeId,
    credential_type: CredentialType,
    credential_hash: &str,
    updated_at: DateTime<Utc>,
) -> Result<Option<StoredCredential>, RepositoryError> {
    let row = sqlx::query_as!(
        CredentialRow,
        r#"UPDATE user_credentials
           SET credential_hash = $4, updated_at = $5
           WHERE id = $1 AND user_id = $2 AND credential_type = $3
           RETURNING id, user_id, credential_type, credential_hash, created_at, updated_at"#,
        id.get(),
        user_id.get(),
        credential_type.as_str(),
        credential_hash,
        updated_at
    )
    .fetch_optional(&mut *connection)
    .await
    .map_err(map_write_error)?;
    row.map(CredentialRow::into_domain).transpose()
}

pub(super) async fn delete(
    connection: &mut PgConnection,
    id: SnowflakeId,
    user_id: SnowflakeId,
    credential_type: CredentialType,
) -> Result<bool, RepositoryError> {
    let result = sqlx::query!(
        r#"DELETE FROM user_credentials
           WHERE id = $1 AND user_id = $2 AND credential_type = $3"#,
        id.get(),
        user_id.get(),
        credential_type.as_str()
    )
    .execute(&mut *connection)
    .await
    .map_err(|error| {
        RepositoryError::Db(crate::error::sql_error("credential.repository", error).into())
    })?;
    Ok(result.rows_affected() == 1)
}

fn map_write_error(error: sqlx::Error) -> RepositoryError {
    let error = crate::error::sql_error("credential.repository.write", error);
    RepositoryError::Db(map_known_constraints(
        error,
        &[("23505", "user_credentials_user_type_key", DbError::Conflict)],
    ))
}

impl CredentialRepository for PgConnection {
    async fn find_by_user_and_type(
        &mut self,
        user_id: SnowflakeId,
        credential_type: CredentialType,
    ) -> Result<Option<StoredCredential>, CredentialError> {
        self::find_by_user_and_type(self, user_id, credential_type)
            .await
            .map_err(Into::into)
    }

    async fn insert(
        &mut self,
        id: SnowflakeId,
        user_id: SnowflakeId,
        credential_type: CredentialType,
        credential_hash: &str,
        now: DateTime<Utc>,
    ) -> Result<StoredCredential, CredentialError> {
        self::insert(self, id, user_id, credential_type, credential_hash, now)
            .await
            .map_err(Into::into)
    }

    async fn update_hash(
        &mut self,
        id: SnowflakeId,
        user_id: SnowflakeId,
        credential_type: CredentialType,
        credential_hash: &str,
        updated_at: DateTime<Utc>,
    ) -> Result<Option<StoredCredential>, CredentialError> {
        self::update_hash(
            self,
            id,
            user_id,
            credential_type,
            credential_hash,
            updated_at,
        )
        .await
        .map_err(Into::into)
    }

    async fn delete(
        &mut self,
        id: SnowflakeId,
        user_id: SnowflakeId,
        credential_type: CredentialType,
    ) -> Result<bool, CredentialError> {
        self::delete(self, id, user_id, credential_type)
            .await
            .map_err(Into::into)
    }
}
