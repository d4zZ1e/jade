use crate::credential::domain::error::CredentialError;
use crate::credential::domain::{CredentialType, StoredCredential};
use chrono::{DateTime, Utc};
use iam_http::SnowflakeId;

pub(crate) trait CredentialRepository {
    async fn find_by_user_and_type(
        &mut self,
        user_id: SnowflakeId,
        credential_type: CredentialType,
    ) -> Result<Option<StoredCredential>, CredentialError>;

    async fn insert(
        &mut self,
        id: SnowflakeId,
        user_id: SnowflakeId,
        credential_type: CredentialType,
        credential_hash: &str,
        now: DateTime<Utc>,
    ) -> Result<StoredCredential, CredentialError>;

    async fn update_hash(
        &mut self,
        id: SnowflakeId,
        user_id: SnowflakeId,
        credential_type: CredentialType,
        credential_hash: &str,
        updated_at: DateTime<Utc>,
    ) -> Result<Option<StoredCredential>, CredentialError>;

    async fn delete(
        &mut self,
        id: SnowflakeId,
        user_id: SnowflakeId,
        credential_type: CredentialType,
    ) -> Result<bool, CredentialError>;
}
