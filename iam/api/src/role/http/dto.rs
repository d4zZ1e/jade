use super::error::RoleError;
use crate::role::domain::{NewRole, Role, RoleChanges, RoleFilter, RoleStatus, ValidationIssue};
use crate::{Permission, PermissionStatus, ResourceScope};
use chrono::{DateTime, Utc};
use iam_http::SnowflakeId;
use iam_http::{PageRequest, PatchField};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CreateRoleRequest {
    pub code: String,
    pub name: String,
    pub description: Option<String>,
}

impl From<CreateRoleRequest> for NewRole {
    fn from(request: CreateRoleRequest) -> Self {
        Self {
            code: request.code,
            name: request.name,
            description: request.description,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct UpdateRoleRequest {
    #[serde(default)]
    pub name: PatchField<String>,
    #[serde(default)]
    pub description: PatchField<String>,
    #[serde(default)]
    pub status: PatchField<String>,
    pub version: Option<i64>,
}

impl UpdateRoleRequest {
    pub(super) fn into_changes(self) -> Result<RoleChanges, RoleError> {
        let name = match self.name {
            PatchField::Missing => None,
            PatchField::Null => {
                return Err(validation(
                    "name",
                    "NULL_NOT_ALLOWED",
                    "Name cannot be null",
                ));
            }
            PatchField::Value(value) => Some(value),
        };
        let description = match self.description {
            PatchField::Missing => None,
            PatchField::Null => Some(None),
            PatchField::Value(value) => Some(Some(value)),
        };
        let status = match self.status {
            PatchField::Missing => None,
            PatchField::Null => {
                return Err(validation(
                    "status",
                    "INVALID_STATUS",
                    "Status must be active or disabled",
                ));
            }
            PatchField::Value(value) => Some(RoleStatus::parse(&value).ok_or_else(|| {
                validation(
                    "status",
                    "INVALID_STATUS",
                    "Status must be active or disabled",
                )
            })?),
        };
        Ok(RoleChanges {
            name,
            description,
            status,
            version: self.version.unwrap_or_default(),
        })
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct DeleteRoleQuery {
    pub version: Option<i64>,
}

impl DeleteRoleQuery {
    pub(super) fn version(&self) -> i64 {
        self.version.unwrap_or_default()
    }
}

#[derive(Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct ListRolesQuery {
    pub page: u64,
    pub page_size: u32,
    pub sort: Option<String>,
    pub status: Option<String>,
    pub is_system: Option<bool>,
    pub q: Option<String>,
}

impl Default for ListRolesQuery {
    fn default() -> Self {
        Self {
            page: 1,
            page_size: 20,
            sort: None,
            status: None,
            is_system: None,
            q: None,
        }
    }
}

impl ListRolesQuery {
    pub(super) fn filter(&self) -> Result<RoleFilter, RoleError> {
        let status = self
            .status
            .as_deref()
            .map(|value| {
                RoleStatus::parse(value).ok_or_else(|| {
                    validation(
                        "status",
                        "INVALID_STATUS",
                        "Status must be active or disabled",
                    )
                })
            })
            .transpose()?;
        Ok(RoleFilter {
            status,
            is_system: self.is_system,
            q: self.q.clone(),
        })
    }

    pub(super) fn page_request(&self) -> PageRequest {
        PageRequest {
            page: self.page,
            page_size: self.page_size,
            sort: self.sort.clone(),
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct GrantPermissionRequest {
    pub permission_codes: Vec<String>,
}

#[derive(Debug, Serialize)]
pub(super) struct RoleResponse {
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

impl From<Role> for RoleResponse {
    fn from(role: Role) -> Self {
        Self {
            id: role.id,
            tenant_id: role.tenant_id,
            code: role.code,
            name: role.name,
            description: role.description,
            status: role.status,
            is_system: role.is_system,
            created_at: role.created_at,
            updated_at: role.updated_at,
            version: role.version,
        }
    }
}

#[derive(Debug, Serialize)]
pub(super) struct RolePermissionResponse {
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

impl From<Permission> for RolePermissionResponse {
    fn from(permission: Permission) -> Self {
        Self {
            id: permission.id,
            resource_id: permission.resource_id,
            resource_code: permission.resource_code,
            scope: permission.scope,
            action: permission.action,
            code: permission.code,
            status: permission.status,
            description: permission.description,
            created_at: permission.created_at,
            updated_at: permission.updated_at,
        }
    }
}

fn validation(field: &str, code: &str, message: &str) -> RoleError {
    RoleError::Validation(vec![ValidationIssue::new(field, code, message)])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_role_rejects_scope_and_unknown_fields() {
        let request: CreateRoleRequest =
            serde_json::from_str(r#"{"code":"admin","name":"Admin","description":"Managed role"}"#)
                .unwrap();
        let role = NewRole::from(request);
        assert_eq!(role.code, "admin");
        for raw in [
            r#"{"code":"admin","name":"Admin","tenant_id":"1"}"#,
            r#"{"code":"admin","name":"Admin","is_system":true}"#,
            r#"{"code":"admin","name":"Admin","status":"disabled"}"#,
        ] {
            assert!(serde_json::from_str::<CreateRoleRequest>(raw).is_err());
        }
    }

    #[test]
    fn role_patch_preserves_description_tri_state_and_requires_version() {
        let missing: UpdateRoleRequest = serde_json::from_str(r#"{"version":3}"#).unwrap();
        let changes = missing.into_changes().unwrap();
        assert_eq!(changes.description, None);
        assert_eq!(changes.version, 3);

        let cleared: UpdateRoleRequest =
            serde_json::from_str(r#"{"description":null,"version":3}"#).unwrap();
        assert_eq!(cleared.into_changes().unwrap().description, Some(None));

        let replaced: UpdateRoleRequest =
            serde_json::from_str(r#"{"description":"new","version":3}"#).unwrap();
        assert_eq!(
            replaced.into_changes().unwrap().description,
            Some(Some("new".into()))
        );

        let no_version: UpdateRoleRequest = serde_json::from_str("{}").unwrap();
        assert_eq!(no_version.into_changes().unwrap().version, 0);
        let null_name: UpdateRoleRequest =
            serde_json::from_str(r#"{"name":null,"version":1}"#).unwrap();
        assert!(matches!(
            null_name.into_changes(),
            Err(RoleError::Validation(_))
        ));
        for raw in [
            r#"{"version":1,"tenant_id":"1"}"#,
            r#"{"version":1,"code":"changed"}"#,
            r#"{"version":1,"is_system":false}"#,
        ] {
            assert!(serde_json::from_str::<UpdateRoleRequest>(raw).is_err());
        }
    }

    #[test]
    fn list_and_delete_queries_reject_scope_fields() {
        let query: ListRolesQuery =
            serde_json::from_str(r#"{"status":"active","is_system":false,"page":2}"#).unwrap();
        let filter = query.filter().unwrap();
        assert_eq!(filter.status, Some(RoleStatus::Active));
        assert_eq!(filter.is_system, Some(false));
        assert!(serde_json::from_str::<ListRolesQuery>(r#"{"tenant_id":"1"}"#).is_err());
        let bad: ListRolesQuery = serde_json::from_str(r#"{"status":"paused"}"#).unwrap();
        assert!(matches!(bad.filter(), Err(RoleError::Validation(_))));

        let delete: DeleteRoleQuery = serde_json::from_str(r#"{"version":7}"#).unwrap();
        assert_eq!(delete.version(), 7);
        assert!(serde_json::from_str::<DeleteRoleQuery>(r#"{"tenant_id":"1"}"#).is_err());
    }

    #[test]
    fn grant_permission_request_accepts_only_permission_code_list() {
        let request: GrantPermissionRequest = serde_json::from_str(
            r#"{"permission_codes":["iam:role:read","iam:permission:grant"]}"#,
        )
        .unwrap();
        assert_eq!(
            request.permission_codes,
            vec!["iam:role:read", "iam:permission:grant"]
        );
        assert!(
            serde_json::from_str::<GrantPermissionRequest>(
                r#"{"permission_code":"iam:role:read"}"#
            )
            .is_err()
        );
        assert!(
            serde_json::from_str::<GrantPermissionRequest>(
                r#"{"permission_codes":["iam:role:read"],"extra":true}"#
            )
            .is_err()
        );
    }

    #[test]
    fn role_response_exposes_version_and_whitelist_only() {
        let role = Role {
            id: "9007199254740993".parse().unwrap(),
            tenant_id: Some("9007199254740994".parse().unwrap()),
            code: "admin".into(),
            name: "Admin".into(),
            description: None,
            status: RoleStatus::Active,
            is_system: false,
            created_at: "2026-01-01T00:00:00Z".parse().unwrap(),
            updated_at: "2026-01-01T00:00:00Z".parse().unwrap(),
            version: 2,
        };
        let value = serde_json::to_value(RoleResponse::from(role)).unwrap();
        assert_eq!(value.as_object().unwrap().len(), 10);
        assert_eq!(value["version"], 2);
        assert!(value.get("domain").is_none());
    }
}
