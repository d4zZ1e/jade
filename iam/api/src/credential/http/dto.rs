use crate::credential::domain::{CredentialMetadata, CredentialType};
use chrono::{DateTime, Utc};
use iam_http::SnowflakeId;
use secrecy::SecretString;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SetCredentialRequest {
    pub password: SecretString,
}

#[derive(Serialize)]
pub(super) struct CredentialMetadataResponse {
    pub id: SnowflakeId,
    pub user_id: SnowflakeId,
    pub credential_type: CredentialType,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<CredentialMetadata> for CredentialMetadataResponse {
    fn from(metadata: CredentialMetadata) -> Self {
        Self {
            id: metadata.id,
            user_id: metadata.user_id,
            credential_type: metadata.credential_type,
            created_at: metadata.created_at,
            updated_at: metadata.updated_at,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metadata_response_is_a_five_field_whitelist() {
        let metadata = CredentialMetadata {
            id: "9007199254740993".parse().unwrap(),
            user_id: "9007199254740994".parse().unwrap(),
            credential_type: CredentialType::Password,
            created_at: "2026-01-01T00:00:00Z".parse().unwrap(),
            updated_at: "2026-01-01T00:00:00Z".parse().unwrap(),
        };
        let response = serde_json::to_value(CredentialMetadataResponse::from(metadata)).unwrap();
        let object = response.as_object().unwrap();
        assert_eq!(object.len(), 5);
        assert_eq!(response["id"], "9007199254740993");
        assert_eq!(response["credential_type"], "password");
        assert!(response.get("credential_hash").is_none());
        assert!(response.get("password").is_none());
    }
}
