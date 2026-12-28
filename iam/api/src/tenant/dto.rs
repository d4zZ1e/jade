use super::{
    domain::{NewTenant, Tenant, TenantChanges, TenantStatus, ValidationIssue},
    error::TenantError,
};
use chrono::{DateTime, Utc};
use iam_core::{RequestId, SnowflakeId};
use iam_http::{PageRequest, Pagination, PatchField};
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CreateTenantRequest {
    pub code: String,
    pub name: String,
}

impl From<CreateTenantRequest> for NewTenant {
    fn from(request: CreateTenantRequest) -> Self {
        Self {
            code: request.code,
            name: request.name,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct UpdateTenantRequest {
    #[serde(default)]
    pub name: PatchField<String>,
    #[serde(default)]
    pub status: PatchField<String>,
}

impl UpdateTenantRequest {
    pub(super) fn into_changes(self) -> Result<TenantChanges, TenantError> {
        let name = match self.name {
            PatchField::Missing => None,
            PatchField::Null => {
                return Err(TenantError::Validation(vec![ValidationIssue::new(
                    "name",
                    "NULL_NOT_ALLOWED",
                    "Name cannot be null",
                )]));
            }
            PatchField::Value(value) => Some(value),
        };
        let status = match self.status {
            PatchField::Missing => None,
            PatchField::Null => {
                return Err(TenantError::Validation(vec![ValidationIssue::new(
                    "status",
                    "INVALID_STATUS",
                    "Status must be active or disabled",
                )]));
            }
            PatchField::Value(value) => Some(TenantStatus::parse(&value).ok_or_else(|| {
                TenantError::Validation(vec![ValidationIssue::new(
                    "status",
                    "INVALID_STATUS",
                    "Status must be active or disabled",
                )])
            })?),
        };
        Ok(TenantChanges { name, status })
    }
}

#[derive(Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct ListTenantsQuery {
    pub page: u64,
    pub page_size: u32,
    pub sort: Option<String>,
    pub status: Option<String>,
}

impl Default for ListTenantsQuery {
    fn default() -> Self {
        Self {
            page: 1,
            page_size: 20,
            sort: None,
            status: None,
        }
    }
}

impl ListTenantsQuery {
    pub(super) fn page_request(&self) -> PageRequest {
        PageRequest {
            page: self.page,
            page_size: self.page_size,
            sort: self.sort.clone(),
        }
    }
}

#[derive(Serialize)]
pub(super) struct TenantResponse {
    pub id: SnowflakeId,
    pub code: String,
    pub name: String,
    pub status: TenantStatus,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<Tenant> for TenantResponse {
    fn from(tenant: Tenant) -> Self {
        Self {
            id: tenant.id,
            code: tenant.code,
            name: tenant.name,
            status: tenant.status,
            created_at: tenant.created_at,
            updated_at: tenant.updated_at,
        }
    }
}

#[derive(Serialize)]
pub(super) struct TenantListResponse {
    pub data: Vec<TenantResponse>,
    pub pagination: Pagination,
    pub request_id: RequestId,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patch_dto_preserves_missing_null_and_value_states() {
        let missing: UpdateTenantRequest =
            serde_json::from_str(r#"{"name":"  Updated  "}"#).unwrap();
        assert_eq!(
            missing.into_changes().unwrap().name,
            Some("  Updated  ".into())
        );
        let empty: UpdateTenantRequest = serde_json::from_str("{}").unwrap();
        assert_eq!(empty.into_changes().unwrap(), TenantChanges::default());
        let name_null: UpdateTenantRequest = serde_json::from_str(r#"{"name":null}"#).unwrap();
        assert!(matches!(
            name_null.into_changes(),
            Err(TenantError::Validation(_))
        ));
        let status_null: UpdateTenantRequest = serde_json::from_str(r#"{"status":null}"#).unwrap();
        assert!(matches!(
            status_null.into_changes(),
            Err(TenantError::Validation(_))
        ));
        let immutable: Result<UpdateTenantRequest, _> =
            serde_json::from_str(r#"{"code":"changed"}"#);
        assert!(immutable.is_err());
    }

    #[test]
    fn response_serializes_only_public_tenant_fields() {
        let tenant = Tenant {
            id: "9007199254740993".parse().unwrap(),
            code: "acme".into(),
            name: "Acme".into(),
            status: TenantStatus::Active,
            created_at: "2026-01-01T00:00:00Z".parse().unwrap(),
            updated_at: "2026-01-01T00:00:00Z".parse().unwrap(),
        };
        let response = serde_json::to_value(TenantResponse::from(tenant)).unwrap();
        let object = response.as_object().unwrap();
        assert_eq!(object.len(), 6);
        assert_eq!(response["id"], "9007199254740993");
        assert_eq!(response["status"], "active");
        assert!(response.get("tenant_id").is_none());
        assert!(response.get("member_id").is_none());
    }
}
