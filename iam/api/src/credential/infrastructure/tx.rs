use super::password;
use crate::credential::domain::error::CredentialError;
use crate::credential::domain::repository::CredentialRepository;
use crate::credential::domain::{CredentialType, StoredCredential};
use chrono::{DateTime, Utc};
use iam_database::PgConnection;
use iam_http::SnowflakeId;
use secrecy::SecretString;

pub(crate) async fn hash_password(secret: SecretString) -> Result<String, CredentialError> {
    password::hash_password(secret).await
}

pub(crate) async fn find_password(
    connection: &mut PgConnection,
    user_id: SnowflakeId,
) -> Result<Option<StoredCredential>, CredentialError> {
    connection
        .find_by_user_and_type(user_id, CredentialType::Password)
        .await
}

pub(crate) async fn insert_password(
    connection: &mut PgConnection,
    credential_id: SnowflakeId,
    user_id: SnowflakeId,
    credential_hash: &str,
    now: DateTime<Utc>,
) -> Result<StoredCredential, CredentialError> {
    connection
        .insert(
            credential_id,
            user_id,
            CredentialType::Password,
            credential_hash,
            now,
        )
        .await
}

pub(crate) async fn rotate_password(
    connection: &mut PgConnection,
    credential_id: SnowflakeId,
    user_id: SnowflakeId,
    credential_hash: &str,
    now: DateTime<Utc>,
) -> Result<Option<StoredCredential>, CredentialError> {
    connection
        .update_hash(
            credential_id,
            user_id,
            CredentialType::Password,
            credential_hash,
            now,
        )
        .await
}

pub(crate) async fn delete_password(
    connection: &mut PgConnection,
    credential_id: SnowflakeId,
    user_id: SnowflakeId,
) -> Result<bool, CredentialError> {
    connection
        .delete(credential_id, user_id, CredentialType::Password)
        .await
}
