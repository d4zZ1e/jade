pub(crate) mod error;
pub(crate) mod repository;

use chrono::{DateTime, Utc};
use iam_http::SnowflakeId;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TenantStatus {
    Active,
    Disabled,
}

impl TenantStatus {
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
pub struct Tenant {
    pub id: SnowflakeId,
    pub code: String,
    pub name: String,
    pub status: TenantStatus,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewTenant {
    pub code: String,
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TenantChanges {
    pub name: Option<String>,
    pub status: Option<TenantStatus>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TenantFilter {
    pub status: Option<TenantStatus>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValidationIssue {
    pub field: String,
    pub code: String,
    pub message: String,
}

impl ValidationIssue {
    pub(super) fn new(field: &str, code: &str, message: &str) -> Self {
        Self {
            field: field.into(),
            code: code.into(),
            message: message.into(),
        }
    }
}

impl NewTenant {
    pub(super) fn normalized(self) -> Result<Self, ValidationIssue> {
        Ok(Self {
            code: normalize_code(&self.code)?,
            name: normalize_name(&self.name)?,
        })
    }
}

impl TenantChanges {
    pub(super) fn normalized(self) -> Result<Self, ValidationIssue> {
        Ok(Self {
            name: self.name.map(|name| normalize_name(&name)).transpose()?,
            status: self.status,
        })
    }
}

impl Tenant {
    pub(super) fn apply_changes(&mut self, changes: &TenantChanges) {
        if let Some(name) = &changes.name {
            self.name.clone_from(name);
        }
        if let Some(status) = changes.status {
            self.status = status;
        }
    }
}

fn normalize_code(raw: &str) -> Result<String, ValidationIssue> {
    let normalized = raw.trim().to_ascii_lowercase();
    let bytes = normalized.as_bytes();
    let valid = (3..=64).contains(&bytes.len())
        && bytes[0].is_ascii_alphanumeric()
        && bytes[1..].iter().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"._-".contains(byte)
        });
    if !valid {
        return Err(ValidationIssue::new(
            "code",
            "INVALID_CODE",
            "Code must be 3-64 lowercase ASCII letters, digits, dots, underscores, or hyphens",
        ));
    }
    Ok(normalized)
}

fn normalize_name(raw: &str) -> Result<String, ValidationIssue> {
    let normalized = raw.trim();
    if normalized.is_empty() || normalized.chars().count() > 128 {
        return Err(ValidationIssue::new(
            "name",
            "INVALID_NAME",
            "Name must be 1-128 characters",
        ));
    }
    Ok(normalized.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_tenant_fields() {
        let tenant = NewTenant {
            code: "  Acme.Prod-01  ".into(),
            name: "  Acme Production  ".into(),
        }
        .normalized()
        .unwrap();
        assert_eq!(tenant.code, "acme.prod-01");
        assert_eq!(tenant.name, "Acme Production");
    }

    #[test]
    fn rejects_invalid_or_overlong_tenant_fields() {
        for code in [
            "ab",
            "bad code",
            "éclair",
            "a1234567890123456789012345678901234567890123456789012345678901234",
        ] {
            let issue = NewTenant {
                code: code.into(),
                name: "Valid".into(),
            }
            .normalized()
            .unwrap_err();
            assert_eq!(issue.field, "code");
        }
        for name in ["", "   ", &"x".repeat(129)] {
            let issue = NewTenant {
                code: "valid".into(),
                name: name.into(),
            }
            .normalized()
            .unwrap_err();
            assert_eq!(issue.field, "name");
        }
    }

    #[test]
    fn applies_optional_name_and_status_changes() {
        let mut tenant = Tenant {
            id: "9007199254740993".parse().unwrap(),
            code: "acme".into(),
            name: "Acme".into(),
            status: TenantStatus::Active,
            created_at: "2026-01-01T00:00:00Z".parse().unwrap(),
            updated_at: "2026-01-01T00:00:00Z".parse().unwrap(),
        };
        tenant.apply_changes(&TenantChanges::default());
        assert_eq!(tenant.name, "Acme");
        tenant.apply_changes(
            &TenantChanges {
                name: Some("Acme Updated".into()),
                status: Some(TenantStatus::Disabled),
            }
            .normalized()
            .unwrap(),
        );
        assert_eq!(tenant.name, "Acme Updated");
        assert_eq!(tenant.status, TenantStatus::Disabled);
    }
}
