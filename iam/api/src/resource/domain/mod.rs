pub(crate) mod catalog;
pub(crate) mod error;
pub(crate) mod repository;

use chrono::{DateTime, Utc};
use iam_http::SnowflakeId;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ResourceScope {
    Platform,
    Tenant,
}

impl ResourceScope {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Platform => "platform",
            Self::Tenant => "tenant",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "platform" => Some(Self::Platform),
            "tenant" => Some(Self::Tenant),
            _ => None,
        }
    }

    /// Whether a resource scope may be assigned in the role domain derived
    /// from `tenant_id` (`None` is the platform domain).
    pub fn matches_role_tenant(self, tenant_id: Option<SnowflakeId>) -> bool {
        matches!(
            (self, tenant_id),
            (Self::Platform, None) | (Self::Tenant, Some(_))
        )
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ResourceStatus {
    Active,
    Disabled,
}

impl ResourceStatus {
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

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PermissionStatus {
    Active,
    Disabled,
}

impl PermissionStatus {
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
pub struct Resource {
    pub id: SnowflakeId,
    pub code: String,
    pub name: String,
    pub scope: ResourceScope,
    pub status: ResourceStatus,
    pub description: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Permission {
    pub id: SnowflakeId,
    pub resource_id: SnowflakeId,
    pub resource_code: String,
    pub scope: ResourceScope,
    pub action: String,
    pub code: String,
    pub status: PermissionStatus,
    pub description: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ResourceFilter {
    pub scope: Option<ResourceScope>,
    pub status: Option<ResourceStatus>,
    pub q: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PermissionFilter {
    pub scope: Option<ResourceScope>,
    pub status: Option<PermissionStatus>,
    pub resource_code: Option<String>,
    pub q: Option<String>,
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

fn valid_segment(segment: &str) -> bool {
    let bytes = segment.as_bytes();
    (1..=32).contains(&bytes.len())
        && bytes[0].is_ascii_lowercase()
        && bytes
            .iter()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"_-".contains(byte))
}

fn invalid_code(field: &str, code: &str, message: &str) -> ValidationIssue {
    ValidationIssue::new(field, code, message)
}

/// Validates the canonical two-segment resource code `<namespace>:<resource>`.
pub fn validate_resource_code(raw: &str) -> Result<(), ValidationIssue> {
    if raw != raw.trim() || raw.len() > 128 {
        return Err(invalid_code(
            "code",
            "INVALID_RESOURCE_CODE",
            "Resource code must be a canonical two-segment lowercase code",
        ));
    }
    let mut segments = raw.split(':');
    let namespace = segments.next().unwrap_or_default();
    let resource = segments.next().unwrap_or_default();
    if segments.next().is_some() || !valid_segment(namespace) || !valid_segment(resource) {
        return Err(invalid_code(
            "code",
            "INVALID_RESOURCE_CODE",
            "Resource code must be <namespace>:<resource> with lowercase segments",
        ));
    }
    Ok(())
}

/// Validates the canonical three-segment permission code
/// `<namespace>:<resource>:<action>`.
pub fn validate_permission_code(raw: &str) -> Result<(), ValidationIssue> {
    if raw != raw.trim() || raw.len() > 160 {
        return Err(invalid_code(
            "code",
            "INVALID_PERMISSION_CODE",
            "Permission code must be a canonical three-segment lowercase code",
        ));
    }
    let segments: Vec<_> = raw.split(':').collect();
    if segments.len() != 3 || segments.iter().any(|segment| !valid_segment(segment)) {
        return Err(invalid_code(
            "code",
            "INVALID_PERMISSION_CODE",
            "Permission code must be <namespace>:<resource>:<action> with lowercase segments",
        ));
    }
    Ok(())
}

pub fn permission_code(resource_code: &str, action: &str) -> Result<String, ValidationIssue> {
    validate_resource_code(resource_code)?;
    if !valid_segment(action) {
        return Err(invalid_code(
            "action",
            "INVALID_ACTION",
            "Action must be 1-32 lowercase ASCII letters, digits, underscores, or hyphens",
        ));
    }
    let code = format!("{resource_code}:{action}");
    validate_permission_code(&code)?;
    Ok(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_resource_and_permission_codes() {
        for code in ["iam:role", "platform:tenant", "billing:invoice"] {
            assert!(validate_resource_code(code).is_ok(), "{code}");
        }
        for code in [
            "role",
            "iam:role:read",
            ":role",
            "iam:",
            "IAM:role",
            "/api/v1/roles",
            "iam:*",
            "iam:role*",
            "iam: role",
            "menu:42",
        ] {
            assert!(validate_resource_code(code).is_err(), "{code}");
        }

        for code in ["iam:role:read", "platform:tenant:disable"] {
            assert!(validate_permission_code(code).is_ok(), "{code}");
        }
        for code in [
            "iam:role",
            "iam:role:read:extra",
            "/api/v1/roles:read",
            "iam:*:read",
            "iam:role:*",
            "IAM:role:read",
            "iam:role:read!",
        ] {
            assert!(validate_permission_code(code).is_err(), "{code}");
        }
        assert_eq!(
            permission_code("iam:role", "assign").unwrap(),
            "iam:role:assign"
        );
        assert!(permission_code("iam", "read").is_err());
        assert!(permission_code("iam:role", "*").is_err());
    }

    #[test]
    fn maps_scopes_to_role_domains() {
        let tenant: SnowflakeId = "7".parse().unwrap();
        assert!(ResourceScope::Platform.matches_role_tenant(None));
        assert!(!ResourceScope::Platform.matches_role_tenant(Some(tenant)));
        assert!(ResourceScope::Tenant.matches_role_tenant(Some(tenant)));
        assert!(!ResourceScope::Tenant.matches_role_tenant(None));
        assert_eq!(ResourceScope::Platform.as_str(), "platform");
        assert_eq!(ResourceScope::Tenant.as_str(), "tenant");
        assert_eq!(
            ResourceScope::parse(ResourceScope::Tenant.as_str()),
            Some(ResourceScope::Tenant)
        );
        assert_eq!(ResourceScope::parse("global"), None);
        assert_eq!(
            ResourceStatus::parse(ResourceStatus::Disabled.as_str()),
            Some(ResourceStatus::Disabled)
        );
        assert_eq!(
            PermissionStatus::parse(PermissionStatus::Active.as_str()),
            Some(PermissionStatus::Active)
        );
        assert_eq!(ResourceStatus::parse("deleted"), None);
        assert_eq!(PermissionStatus::parse("unknown"), None);
    }
}
