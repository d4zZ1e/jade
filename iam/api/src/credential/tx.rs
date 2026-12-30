use super::{
    domain::{CredentialType, StoredCredential},
    error::CredentialError,
    repository,
};
use chrono::{DateTime, Utc};
use iam_database::PgConnection;
use iam_http::SnowflakeId;
use secrecy::SecretString;

pub(crate) async fn hash_password(secret: SecretString) -> Result<String, CredentialError> {
    repository::hash_password(secret).await.map_err(Into::into)
}

pub(crate) async fn find_password(
    connection: &mut PgConnection,
    user_id: SnowflakeId,
) -> Result<Option<StoredCredential>, CredentialError> {
    repository::find_by_user_and_type(connection, user_id, CredentialType::Password)
        .await
        .map_err(Into::into)
}

pub(crate) async fn insert_password(
    connection: &mut PgConnection,
    credential_id: SnowflakeId,
    user_id: SnowflakeId,
    credential_hash: &str,
    now: DateTime<Utc>,
) -> Result<StoredCredential, CredentialError> {
    repository::insert(
        connection,
        credential_id,
        user_id,
        CredentialType::Password,
        credential_hash,
        now,
    )
    .await
    .map_err(Into::into)
}

pub(crate) async fn rotate_password(
    connection: &mut PgConnection,
    credential_id: SnowflakeId,
    user_id: SnowflakeId,
    credential_hash: &str,
    now: DateTime<Utc>,
) -> Result<Option<StoredCredential>, CredentialError> {
    repository::update_hash(
        connection,
        credential_id,
        user_id,
        CredentialType::Password,
        credential_hash,
        now,
    )
    .await
    .map_err(Into::into)
}

pub(crate) async fn delete_password(
    connection: &mut PgConnection,
    credential_id: SnowflakeId,
    user_id: SnowflakeId,
) -> Result<bool, CredentialError> {
    repository::delete(connection, credential_id, user_id, CredentialType::Password)
        .await
        .map_err(Into::into)
}
