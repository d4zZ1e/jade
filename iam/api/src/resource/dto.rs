use super::{
    domain::{
        Permission, PermissionFilter, PermissionStatus, Resource, ResourceFilter, ResourceScope,
        ResourceStatus,
    },
    error::ResourceError,
};
use chrono::{DateTime, Utc};
use iam_core::{RequestId, SnowflakeId};
use iam_http::{PageRequest, Pagination};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct ListTenantPermissionsQuery {
    pub page: u64,
    pub page_size: u32,
    pub sort: Option<String>,
    pub resource_code: Option<String>,
    pub q: Option<String>,
}

impl Default for ListTenantPermissionsQuery {
    fn default() -> Self {
        Self {
            page: 1,
            page_size: 20,
            sort: None,
            resource_code: None,
            q: None,
        }
    }
}

impl ListTenantPermissionsQuery {
    pub(super) fn filter(&self) -> PermissionFilter {
        PermissionFilter {
            scope: Some(ResourceScope::Tenant),
            status: Some(PermissionStatus::Active),
            resource_code: self.resource_code.clone(),
            q: self.q.clone(),
        }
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
#[serde(default, deny_unknown_fields)]
pub(super) struct ListPlatformResourcesQuery {
    pub page: u64,
    pub page_size: u32,
    pub sort: Option<String>,
    pub scope: Option<String>,
    pub status: Option<String>,
    pub q: Option<String>,
}

impl Default for ListPlatformResourcesQuery {
    fn default() -> Self {
        Self {
            page: 1,
            page_size: 20,
            sort: None,
            scope: None,
            status: None,
            q: None,
        }
    }
}

impl ListPlatformResourcesQuery {
    pub(super) fn filter(&self) -> Result<ResourceFilter, ResourceError> {
        let scope = self
            .scope
            .as_deref()
            .map(|value| {
                ResourceScope::parse(value).ok_or_else(|| invalid_enum("scope", "platform/tenant"))
            })
            .transpose()?;
        let status = self
            .status
            .as_deref()
            .map(|value| {
                ResourceStatus::parse(value)
                    .ok_or_else(|| invalid_enum("status", "active/disabled"))
            })
            .transpose()?;
        Ok(ResourceFilter {
            scope,
            status,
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
#[serde(default, deny_unknown_fields)]
pub(super) struct ListPlatformPermissionsQuery {
    pub page: u64,
    pub page_size: u32,
    pub sort: Option<String>,
    pub scope: Option<String>,
    pub status: Option<String>,
    pub resource_code: Option<String>,
    pub q: Option<String>,
}

impl Default for ListPlatformPermissionsQuery {
    fn default() -> Self {
        Self {
            page: 1,
            page_size: 20,
            sort: None,
            scope: None,
            status: None,
            resource_code: None,
            q: None,
        }
    }
}

impl ListPlatformPermissionsQuery {
    pub(super) fn filter(&self) -> Result<PermissionFilter, ResourceError> {
        let scope = self
            .scope
            .as_deref()
            .map(|value| {
                ResourceScope::parse(value).ok_or_else(|| invalid_enum("scope", "platform/tenant"))
            })
            .transpose()?;
        let status = self
            .status
            .as_deref()
            .map(|value| {
                PermissionStatus::parse(value)
                    .ok_or_else(|| invalid_enum("status", "active/disabled"))
            })
            .transpose()?;
        Ok(PermissionFilter {
            scope,
            status,
            resource_code: self.resource_code.clone(),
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

fn invalid_enum(field: &str, values: &str) -> ResourceError {
    ResourceError::Validation(vec![super::domain::ValidationIssue::new(
        field,
        "INVALID_ENUM",
        &format!("{field} must be one of {values}"),
    )])
}

#[derive(Debug, Serialize)]
pub(super) struct ResourceResponse {
    pub id: SnowflakeId,
    pub code: String,
    pub name: String,
    pub scope: ResourceScope,
    pub status: ResourceStatus,
    pub description: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<Resource> for ResourceResponse {
    fn from(resource: Resource) -> Self {
        Self {
            id: resource.id,
            code: resource.code,
            name: resource.name,
            scope: resource.scope,
            status: resource.status,
            description: resource.description,
            created_at: resource.created_at,
            updated_at: resource.updated_at,
        }
    }
}

#[derive(Debug, Serialize)]
pub(super) struct PermissionResponse {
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

impl From<Permission> for PermissionResponse {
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

#[derive(Serialize)]
pub(super) struct ResourceListResponse {
    pub data: Vec<ResourceResponse>,
    pub pagination: Pagination,
    pub request_id: RequestId,
}

#[derive(Serialize)]
pub(super) struct PermissionListResponse {
    pub data: Vec<PermissionResponse>,
    pub pagination: Pagination,
    pub request_id: RequestId,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tenant_permission_query_is_fixed_to_active_tenant_scope() {
        let query: ListTenantPermissionsQuery =
            serde_json::from_str(r#"{"resource_code":"iam:role","q":"read"}"#).unwrap();
        let filter = query.filter();
        assert_eq!(filter.scope, Some(ResourceScope::Tenant));
        assert_eq!(filter.status, Some(PermissionStatus::Active));
        assert_eq!(filter.resource_code.as_deref(), Some("iam:role"));
        for raw in [
            r#"{"tenant_id":"1"}"#,
            r#"{"scope":"platform"}"#,
            r#"{"status":"disabled"}"#,
        ] {
            assert!(serde_json::from_str::<ListTenantPermissionsQuery>(raw).is_err());
        }
    }

    #[test]
    fn platform_catalog_query_validates_enums_and_rejects_unknown_fields() {
        let query: ListPlatformPermissionsQuery =
            serde_json::from_str(r#"{"scope":"platform","status":"active"}"#).unwrap();
        let filter = query.filter().unwrap();
        assert_eq!(filter.scope, Some(ResourceScope::Platform));
        assert_eq!(filter.status, Some(PermissionStatus::Active));

        let bad: ListPlatformResourcesQuery =
            serde_json::from_str(r#"{"scope":"global"}"#).unwrap();
        assert!(matches!(bad.filter(), Err(ResourceError::Validation(_))));
        assert!(
            serde_json::from_str::<ListPlatformResourcesQuery>(r#"{"tenant_id":"1"}"#).is_err()
        );
    }

    #[test]
    fn responses_expose_only_catalog_fields() {
        let permission = Permission {
            id: "9007199254740993".parse().unwrap(),
            resource_id: "9007199254740994".parse().unwrap(),
            resource_code: "iam:role".into(),
            scope: ResourceScope::Tenant,
            action: "read".into(),
            code: "iam:role:read".into(),
            status: PermissionStatus::Active,
            description: None,
            created_at: "2026-01-01T00:00:00Z".parse().unwrap(),
            updated_at: "2026-01-01T00:00:00Z".parse().unwrap(),
        };
        let value = serde_json::to_value(PermissionResponse::from(permission)).unwrap();
        assert_eq!(value.as_object().unwrap().len(), 10);
        assert_eq!(value["code"], "iam:role:read");
        assert!(value.get("tenant_id").is_none());
    }
}
