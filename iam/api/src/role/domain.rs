use chrono::{DateTime, Utc};
use iam_core::SnowflakeId;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RoleStatus {
    Active,
    Disabled,
}

impl RoleStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Disabled => "disabled",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "active" => Some(Self::Active),
            "disabled" => Some(Self::Disabled),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Role {
    pub id: SnowflakeId,
    pub tenant_id: Option<SnowflakeId>,
    pub code: String,
    pub name: String,
    pub description: Option<String>,
    pub status: RoleStatus,
    pub is_system: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub version: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewRole {
    pub code: String,
    pub name: String,
    pub description: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoleChanges {
    pub name: Option<String>,
    /// `None` means missing, `Some(None)` clears, `Some(Some(value))` replaces.
    pub description: Option<Option<String>>,
    pub status: Option<RoleStatus>,
    pub version: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RoleFilter {
    pub status: Option<RoleStatus>,
    pub is_system: Option<bool>,
    pub q: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RolePermissionPolicy {
    pub domain: String,
    pub role_id: SnowflakeId,
    pub resource_code: String,
    pub action: String,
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

/// Returns the internal authorization domain for a role's tenant scope.
/// Platform roles have no tenant; tenant roles live in `tenant:<id>`.
pub(crate) fn role_domain(tenant_id: Option<SnowflakeId>) -> String {
    match tenant_id {
        None => "platform".to_owned(),
        Some(tenant_id) => format!("tenant:{tenant_id}"),
    }
}

pub(crate) fn tenant_domain(tenant_id: SnowflakeId) -> String {
    format!("tenant:{tenant_id}")
}

impl NewRole {
    pub(crate) fn normalized(self) -> Result<Self, ValidationIssue> {
        Ok(Self {
            code: normalize_role_code(&self.code)?,
            name: normalize_role_name(&self.name)?,
            description: normalize_description(self.description)?,
        })
    }
}

impl RoleChanges {
    pub(crate) fn normalized(self) -> Result<Self, ValidationIssue> {
        if self.version <= 0 {
            return Err(ValidationIssue::new(
                "version",
                "INVALID_VERSION",
                "Version must be a positive integer",
            ));
        }
        Ok(Self {
            name: self
                .name
                .map(|name| normalize_role_name(&name))
                .transpose()?,
            description: match self.description {
                None => None,
                Some(None) => Some(None),
                Some(Some(value)) => Some(normalize_description(Some(value))?),
            },
            status: self.status,
            version: self.version,
        })
    }
}

impl Role {
    pub(crate) fn apply_changes(&mut self, changes: &RoleChanges) {
        if let Some(name) = &changes.name {
            self.name.clone_from(name);
        }
        if let Some(description) = &changes.description {
            self.description.clone_from(description);
        }
        if let Some(status) = changes.status {
            self.status = status;
        }
    }
}

pub(crate) fn normalize_role_code(raw: &str) -> Result<String, ValidationIssue> {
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
            "INVALID_ROLE_CODE",
            "Role code must be 3-64 lowercase ASCII letters, digits, dots, underscores, or hyphens",
        ));
    }
    Ok(normalized)
}

pub(crate) fn normalize_role_name(raw: &str) -> Result<String, ValidationIssue> {
    let normalized = raw.trim();
    if normalized.is_empty() || normalized.chars().count() > 128 {
        return Err(ValidationIssue::new(
            "name",
            "INVALID_ROLE_NAME",
            "Role name must be 1-128 characters",
        ));
    }
    Ok(normalized.to_owned())
}

fn normalize_description(raw: Option<String>) -> Result<Option<String>, ValidationIssue> {
    raw.map(|value| {
        let normalized = value.trim();
        if normalized.chars().count() > 512 {
            return Err(ValidationIssue::new(
                "description",
                "INVALID_DESCRIPTION",
                "Description must be at most 512 characters",
            ));
        }
        Ok((!normalized.is_empty()).then(|| normalized.to_owned()))
    })
    .transpose()
    .map(Option::flatten)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_valid_role_fields_and_rejects_invalid_codes() {
        let role = NewRole {
            code: "  Tenant.Admin_01  ".into(),
            name: "  Tenant Admin  ".into(),
            description: Some("  manages tenant  ".into()),
        }
        .normalized()
        .unwrap();
        assert_eq!(role.code, "tenant.admin_01");
        assert_eq!(role.name, "Tenant Admin");
        assert_eq!(role.description.as_deref(), Some("manages tenant"));
        assert_eq!(
            NewRole {
                code: "ADMIN".into(),
                name: "Admin".into(),
                description: None,
            }
            .normalized()
            .unwrap()
            .code,
            "admin"
        );
        for code in ["ab", "bad code", "éclair", "*", "x".repeat(65).as_str()] {
            assert!(
                NewRole {
                    code: code.into(),
                    name: "Valid".into(),
                    description: None,
                }
                .normalized()
                .is_err(),
                "{code}"
            );
        }
        for name in ["", "   ", &"x".repeat(129)] {
            assert!(
                NewRole {
                    code: "valid".into(),
                    name: name.into(),
                    description: None,
                }
                .normalized()
                .is_err()
            );
        }
        assert!(
            NewRole {
                code: "valid".into(),
                name: "Valid".into(),
                description: Some("x".repeat(513)),
            }
            .normalized()
            .is_err()
        );
    }

    #[test]
    fn patch_preserves_description_tri_state() {
        let mut role = Role {
            id: "9007199254740993".parse().unwrap(),
            tenant_id: Some("9007199254740994".parse().unwrap()),
            code: "admin".into(),
            name: "Admin".into(),
            description: Some("original".into()),
            status: RoleStatus::Active,
            is_system: false,
            created_at: "2026-01-01T00:00:00Z".parse().unwrap(),
            updated_at: "2026-01-01T00:00:00Z".parse().unwrap(),
            version: 1,
        };
        let missing = RoleChanges {
            name: None,
            description: None,
            status: None,
            version: 1,
        }
        .normalized()
        .unwrap();
        role.apply_changes(&missing);
        assert_eq!(role.description.as_deref(), Some("original"));

        let cleared = RoleChanges {
            name: None,
            description: Some(None),
            status: None,
            version: 1,
        }
        .normalized()
        .unwrap();
        role.apply_changes(&cleared);
        assert!(role.description.is_none());

        let replaced = RoleChanges {
            name: Some("  Renamed  ".into()),
            description: Some(Some("  new text  ".into())),
            status: Some(RoleStatus::Disabled),
            version: 1,
        }
        .normalized()
        .unwrap();
        role.apply_changes(&replaced);
        assert_eq!(role.name, "Renamed");
        assert_eq!(role.description.as_deref(), Some("new text"));
        assert_eq!(role.status, RoleStatus::Disabled);
        assert!(
            RoleChanges {
                name: None,
                description: None,
                status: None,
                version: 0,
            }
            .normalized()
            .is_err()
        );
    }

    #[test]
    fn maps_role_scope_to_internal_domain() {
        let tenant: SnowflakeId = "42".parse().unwrap();
        assert_eq!(role_domain(None), "platform");
        assert_eq!(role_domain(Some(tenant)), "tenant:42");
        assert_eq!(tenant_domain(tenant), "tenant:42");
        assert_eq!(RoleStatus::parse("active"), Some(RoleStatus::Active));
        assert_eq!(RoleStatus::parse("disabled"), Some(RoleStatus::Disabled));
        assert_eq!(RoleStatus::parse("removed"), None);
    }
}
