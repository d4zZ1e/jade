pub(crate) mod error;
pub(crate) mod repository;

use chrono::{DateTime, Utc};
use iam_http::SnowflakeId;
use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Serialize};

pub const PASSWORD_MIN_BYTES: usize = 12;
pub const PASSWORD_MAX_BYTES: usize = 128;

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CredentialType {
    Password,
}

impl CredentialType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Password => "password",
        }
    }

    pub(crate) fn parse(value: &str) -> Option<Self> {
        match value {
            "password" => Some(Self::Password),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CredentialMetadata {
    pub id: SnowflakeId,
    pub user_id: SnowflakeId,
    pub credential_type: CredentialType,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

pub(crate) struct StoredCredential {
    pub id: SnowflakeId,
    pub user_id: SnowflakeId,
    pub credential_type: CredentialType,
    pub credential_hash: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl StoredCredential {
    pub fn metadata(&self) -> CredentialMetadata {
        CredentialMetadata {
            id: self.id,
            user_id: self.user_id,
            credential_type: self.credential_type,
            created_at: self.created_at,
            updated_at: self.updated_at,
        }
    }
}

impl std::fmt::Debug for StoredCredential {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("StoredCredential")
            .field("id", &self.id)
            .field("user_id", &self.user_id)
            .field("credential_type", &self.credential_type)
            .field("credential_hash", &"[REDACTED]")
            .field("created_at", &self.created_at)
            .field("updated_at", &self.updated_at)
            .finish()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CredentialValidationIssue {
    pub field: String,
    pub code: String,
    pub message: String,
}

impl CredentialValidationIssue {
    pub fn new(field: &str, code: &str, message: &str) -> Self {
        Self {
            field: field.into(),
            code: code.into(),
            message: message.into(),
        }
    }
}

pub(crate) fn validate_password(secret: &SecretString) -> Result<(), CredentialValidationIssue> {
    let length = secret.expose_secret().len();
    if !(PASSWORD_MIN_BYTES..=PASSWORD_MAX_BYTES).contains(&length) {
        return Err(CredentialValidationIssue::new(
            "password",
            "INVALID_LENGTH",
            "Password must be 12-128 UTF-8 bytes",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use secrecy::ExposeSecret;

    #[test]
    fn password_length_counts_raw_utf8_bytes_without_trimming() {
        for valid in [
            "123456789012".to_owned(),
            "éééééé".to_owned(),
            " 1234567890 ".to_owned(),
            "x".repeat(PASSWORD_MAX_BYTES),
        ] {
            assert!(valid.len() >= PASSWORD_MIN_BYTES);
            assert!(validate_password(&SecretString::from(valid)).is_ok());
        }
        for invalid in ["short".to_owned(), "x".repeat(PASSWORD_MAX_BYTES + 1)] {
            let issue = validate_password(&SecretString::from(invalid)).unwrap_err();
            assert_eq!(issue.field, "password");
            assert_eq!(issue.code, "INVALID_LENGTH");
        }
        let untrimmed = SecretString::from("  tiny  ".to_owned());
        assert_eq!(untrimmed.expose_secret(), "  tiny  ");
        assert!(validate_password(&untrimmed).is_err());
    }

    #[test]
    fn credential_type_matches_sql_and_wire_contract() {
        assert_eq!(CredentialType::Password.as_str(), "password");
        assert_eq!(
            CredentialType::parse("password"),
            Some(CredentialType::Password)
        );
        assert_eq!(
            serde_json::to_value(CredentialType::Password).unwrap(),
            serde_json::json!("password")
        );
        assert!(CredentialType::parse("unknown").is_none());
    }

    #[test]
    fn metadata_and_debug_whitelist_never_expose_verifier_or_secret() {
        let sentinel = "credential-sentinel-{{SECRET_5p4xi9f6}}";
        let stored = StoredCredential {
            id: "9007199254740993".parse().unwrap(),
            user_id: "9007199254740994".parse().unwrap(),
            credential_type: CredentialType::Password,
            credential_hash: format!("verifier-{sentinel}"),
            created_at: "2026-01-01T00:00:00Z".parse().unwrap(),
            updated_at: "2026-01-01T00:00:00Z".parse().unwrap(),
        };
        let debug = format!("{stored:?}");
        assert!(debug.contains("[REDACTED]"));
        assert!(!debug.contains(sentinel));
        assert!(!debug.contains("credential_hash\":"));
        let metadata = serde_json::to_value(stored.metadata()).unwrap();
        assert_eq!(metadata["id"], "9007199254740993");
        assert_eq!(metadata["credential_type"], "password");
        assert_eq!(metadata.as_object().unwrap().len(), 5);
        assert!(!metadata.to_string().contains(sentinel));
        assert!(metadata.get("credential_hash").is_none());
    }
}
