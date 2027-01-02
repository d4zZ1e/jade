use crate::credential::domain::error::CredentialError;
use crate::credential::domain::repository::CredentialRepository;
use crate::credential::domain::{CredentialMetadata, CredentialType, validate_password};
use crate::credential::infrastructure::password::verify_password as verify_hash;
use iam_database::PgPool;
use iam_http::SnowflakeId;
use secrecy::SecretString;

const LOGIN_DUMMY_PASSWORD_HASH: &str = "$argon2id$v=19$m=19456,t=2,p=1$ZHVtbXktYXV0aC1zYWx0LTE2$F3jRrLeYGtu9l/Fu47Z7NtCb647xyycte8QErSbymjo";

#[derive(Clone)]
pub struct CredentialService {
    pool: PgPool,
}

impl CredentialService {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn get_password_metadata(
        &self,
        user_id: SnowflakeId,
    ) -> Result<CredentialMetadata, CredentialError> {
        let mut connection = self.pool.acquire().await.map_err(|error| {
            crate::error::sql_error("credential.acquire", error);
            CredentialError::Internal
        })?;
        connection
            .find_by_user_and_type(user_id, CredentialType::Password)
            .await?
            .map(|credential| credential.metadata())
            .ok_or(CredentialError::NotFound)
    }

    pub async fn verify_password(
        &self,
        user_id: SnowflakeId,
        secret: SecretString,
    ) -> Result<Option<bool>, CredentialError> {
        validate_password(&secret)?;
        let mut connection = self.pool.acquire().await.map_err(|error| {
            crate::error::sql_error("credential.acquire", error);
            CredentialError::Internal
        })?;
        let Some(credential) = connection
            .find_by_user_and_type(user_id, CredentialType::Password)
            .await?
        else {
            return Ok(None);
        };
        verify_hash(credential.credential_hash, secret)
            .await
            .map(Some)
    }

    pub(crate) async fn verify_login_password(
        &self,
        eligible_user_id: Option<SnowflakeId>,
        secret: SecretString,
    ) -> Result<bool, CredentialError> {
        let credential_hash = if let Some(user_id) = eligible_user_id {
            let mut connection = self.pool.acquire().await.map_err(|error| {
                crate::error::sql_error("credential.acquire", error);
                CredentialError::Internal
            })?;
            connection
                .find_by_user_and_type(user_id, CredentialType::Password)
                .await?
                .map(|credential| credential.credential_hash)
        } else {
            None
        };
        let has_credential = credential_hash.is_some();
        let verifier = credential_hash.unwrap_or_else(|| LOGIN_DUMMY_PASSWORD_HASH.to_owned());
        let matched = verify_hash(verifier, secret).await?;
        Ok(has_credential && matched)
    }
}
