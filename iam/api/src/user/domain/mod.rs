pub(crate) mod error;
pub(crate) mod repository;

use chrono::{DateTime, Utc};
use iam_http::SnowflakeId;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum UserStatus {
    Active,
    Disabled,
}

impl UserStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Disabled => "disabled",
        }
    }

    pub(crate) fn parse(value: &str) -> Option<Self> {
        match value {
            "active" => Some(Self::Active),
            "disabled" => Some(Self::Disabled),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct User {
    pub id: SnowflakeId,
    pub username: String,
    pub email: String,
    pub display_name: Option<String>,
    pub status: UserStatus,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewUser {
    pub username: String,
    pub email: String,
    pub display_name: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UserChanges {
    pub email: Option<String>,
    pub display_name: Option<Option<String>>,
    pub status: Option<UserStatus>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UserFilter {
    pub status: Option<UserStatus>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValidationIssue {
    pub field: String,
    pub code: String,
    pub message: String,
}

impl ValidationIssue {
    pub fn new(field: &str, code: &str, message: &str) -> Self {
        Self {
            field: field.into(),
            code: code.into(),
            message: message.into(),
        }
    }
}

impl NewUser {
    pub(crate) fn normalized(self) -> Result<Self, ValidationIssue> {
        Ok(Self {
            username: normalize_username(&self.username)?,
            email: normalize_email(&self.email)?,
            display_name: normalize_optional_display_name(self.display_name)?,
        })
    }
}

impl UserChanges {
    pub(crate) fn normalized(self) -> Result<Self, ValidationIssue> {
        Ok(Self {
            email: self
                .email
                .map(|email| normalize_email(&email))
                .transpose()?,
            display_name: match self.display_name {
                value @ (None | Some(None)) => value,
                Some(Some(value)) => Some(Some(normalize_display_name(&value)?)),
            },
            status: self.status,
        })
    }
}

impl User {
    pub(crate) fn apply_changes(&mut self, changes: &UserChanges) {
        if let Some(email) = &changes.email {
            self.email.clone_from(email);
        }
        if let Some(display_name) = &changes.display_name {
            self.display_name.clone_from(display_name);
        }
        if let Some(status) = changes.status {
            self.status = status;
        }
    }
}

pub(crate) fn normalize_username(raw: &str) -> Result<String, ValidationIssue> {
    let normalized = raw.trim().to_ascii_lowercase();
    let bytes = normalized.as_bytes();
    let valid = (3..=32).contains(&bytes.len())
        && bytes[0].is_ascii_alphanumeric()
        && bytes[1..].iter().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"._-".contains(byte)
        });
    if !valid {
        return Err(ValidationIssue::new(
            "username",
            "INVALID_USERNAME",
            "Username must be 3-32 lowercase ASCII letters, digits, dots, underscores, or hyphens",
        ));
    }
    Ok(normalized)
}

fn normalize_email(raw: &str) -> Result<String, ValidationIssue> {
    let normalized = raw.trim().to_ascii_lowercase();
    let invalid = || {
        ValidationIssue::new(
            "email",
            "INVALID_EMAIL",
            "Email address must be a valid normalized address",
        )
    };
    if !(5..=254).contains(&normalized.len()) {
        return Err(invalid());
    }
    let (local, domain) = normalized.split_once('@').ok_or_else(invalid)?;
    if local.is_empty()
        || domain.is_empty()
        || domain.contains('@')
        || local.len() > 64
        || local.starts_with('.')
        || local.ends_with('.')
        || local.contains("..")
        || !local
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b".!#$%&'*+/=?^_`{|}~-".contains(&byte))
    {
        return Err(invalid());
    }
    let labels: Vec<_> = domain.split('.').collect();
    if labels.len() < 2
        || labels.iter().any(|label| {
            label.is_empty()
                || label.len() > 63
                || !label.as_bytes()[0].is_ascii_alphanumeric()
                || !label.as_bytes()[label.len() - 1].is_ascii_alphanumeric()
                || !label
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        })
    {
        return Err(invalid());
    }
    let Some(top_level) = labels.last() else {
        return Err(invalid());
    };
    if top_level.len() < 2 || !top_level.bytes().all(|byte| byte.is_ascii_alphabetic()) {
        return Err(invalid());
    }
    Ok(normalized)
}

fn normalize_optional_display_name(
    display_name: Option<String>,
) -> Result<Option<String>, ValidationIssue> {
    display_name
        .map(|value| normalize_display_name(&value))
        .transpose()
}

fn normalize_display_name(raw: &str) -> Result<String, ValidationIssue> {
    let normalized = raw.trim();
    if normalized.is_empty() || normalized.chars().count() > 100 {
        return Err(ValidationIssue::new(
            "display_name",
            "INVALID_DISPLAY_NAME",
            "Display name must be 1-100 characters",
        ));
    }
    Ok(normalized.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_identity_fields() {
        let user = NewUser {
            username: "  Alice.Admin  ".into(),
            email: "  Alice@Example.COM ".into(),
            display_name: Some("  Alice  ".into()),
        }
        .normalized()
        .unwrap();
        assert_eq!(user.username, "alice.admin");
        assert_eq!(user.email, "alice@example.com");
        assert_eq!(user.display_name.as_deref(), Some("Alice"));
    }

    #[test]
    fn rejects_invalid_or_overlong_fields() {
        for username in [
            "ab",
            "bad name",
            "éclair",
            "a12345678901234567890123456789012",
        ] {
            let error = NewUser {
                username: username.into(),
                email: "valid@example.com".into(),
                display_name: None,
            }
            .normalized()
            .unwrap_err();
            assert_eq!(error.field, "username");
        }
        for email in [
            "missing-at.example.com",
            "a@b",
            "bad..dots@example.com",
            "user name@example.com",
        ] {
            let result = NewUser {
                username: "validname".into(),
                email: email.into(),
                display_name: None,
            }
            .normalized();
            assert!(result.is_err(), "{email}");
        }
        assert!(
            NewUser {
                username: "validname".into(),
                email: "valid@example.com".into(),
                display_name: Some("x".repeat(101)),
            }
            .normalized()
            .is_err()
        );
    }

    #[test]
    fn patch_preserves_missing_null_and_value_states() {
        let mut user = User {
            id: "9007199254740993".parse().unwrap(),
            username: "alice".into(),
            email: "alice@example.com".into(),
            display_name: Some("Alice".into()),
            status: UserStatus::Active,
            created_at: "2026-01-01T00:00:00Z".parse().unwrap(),
            updated_at: "2026-01-01T00:00:00Z".parse().unwrap(),
        };
        let missing = UserChanges {
            display_name: None,
            ..Default::default()
        }
        .normalized()
        .unwrap();
        user.apply_changes(&missing);
        assert_eq!(user.display_name.as_deref(), Some("Alice"));

        let cleared = UserChanges {
            display_name: Some(None),
            ..Default::default()
        }
        .normalized()
        .unwrap();
        user.apply_changes(&cleared);
        assert!(user.display_name.is_none());

        let replaced = UserChanges {
            display_name: Some(Some("  Sample User  ".into())),
            status: Some(UserStatus::Disabled),
            ..Default::default()
        }
        .normalized()
        .unwrap();
        user.apply_changes(&replaced);
        assert_eq!(user.display_name.as_deref(), Some("Sample User"));
        assert_eq!(user.status, UserStatus::Disabled);
    }

    #[test]
    fn user_model_is_exhaustively_personal_data_only() {
        let user = User {
            id: "1".parse().unwrap(),
            username: "alice".into(),
            email: "alice@example.com".into(),
            display_name: None,
            status: UserStatus::Active,
            created_at: "2026-01-01T00:00:00Z".parse().unwrap(),
            updated_at: "2026-01-01T00:00:00Z".parse().unwrap(),
        };
        let User {
            id,
            username,
            email,
            display_name,
            status,
            created_at,
            updated_at,
        } = user;
        assert_eq!(id.get(), 1);
        assert_eq!(username, "alice");
        assert_eq!(email, "alice@example.com");
        assert!(display_name.is_none());
        assert_eq!(status, UserStatus::Active);
        assert!(!created_at.to_rfc3339().is_empty());
        assert!(!updated_at.to_rfc3339().is_empty());
    }
}
