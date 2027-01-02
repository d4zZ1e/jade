use crate::TenantStatus;
use crate::overview::domain::TenantOverview;
use chrono::{DateTime, Utc};
use iam_http::SnowflakeId;
use serde::Serialize;

#[derive(Serialize)]
pub(super) struct TenantOverviewResponse {
    pub tenant_id: SnowflakeId,
    pub code: String,
    pub name: String,
    pub status: TenantStatus,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub runtime_seconds: u64,
    pub member_count: u64,
    pub active_member_count: u64,
    pub disabled_member_count: u64,
    pub removed_member_count: u64,
    pub role_count: u64,
    pub active_role_count: u64,
    pub disabled_role_count: u64,
    pub system_role_count: u64,
    pub custom_role_count: u64,
    pub available_permission_count: u64,
    pub member_role_assignment_count: u64,
    pub role_permission_grant_count: u64,
}

impl From<TenantOverview> for TenantOverviewResponse {
    fn from(overview: TenantOverview) -> Self {
        Self {
            tenant_id: overview.tenant_id,
            code: overview.code,
            name: overview.name,
            status: overview.status,
            created_at: overview.created_at,
            updated_at: overview.updated_at,
            runtime_seconds: overview.runtime_seconds,
            member_count: overview.member_count,
            active_member_count: overview.active_member_count,
            disabled_member_count: overview.disabled_member_count,
            removed_member_count: overview.removed_member_count,
            role_count: overview.role_count,
            active_role_count: overview.active_role_count,
            disabled_role_count: overview.disabled_role_count,
            system_role_count: overview.system_role_count,
            custom_role_count: overview.custom_role_count,
            available_permission_count: overview.available_permission_count,
            member_role_assignment_count: overview.member_role_assignment_count,
            role_permission_grant_count: overview.role_permission_grant_count,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn response_serializes_the_complete_overview_contract() {
        let overview = TenantOverview {
            tenant_id: "9007199254740993".parse().unwrap(),
            code: "acme".into(),
            name: "Acme".into(),
            status: TenantStatus::Active,
            created_at: "2026-01-01T00:00:00Z".parse().unwrap(),
            updated_at: "2026-01-02T00:00:00Z".parse().unwrap(),
            runtime_seconds: 86_400,
            member_count: 5,
            active_member_count: 3,
            disabled_member_count: 1,
            removed_member_count: 1,
            role_count: 4,
            active_role_count: 3,
            disabled_role_count: 1,
            system_role_count: 1,
            custom_role_count: 3,
            available_permission_count: 11,
            member_role_assignment_count: 6,
            role_permission_grant_count: 8,
        };
        let response = serde_json::to_value(TenantOverviewResponse::from(overview)).unwrap();
        let object = response.as_object().unwrap();
        assert_eq!(object.len(), 19);
        assert_eq!(response["tenant_id"], "9007199254740993");
        assert_eq!(response["status"], "active");
        assert_eq!(response["runtime_seconds"], 86_400);
        assert_eq!(response["member_count"], 5);
        assert_eq!(response["active_member_count"], 3);
        assert_eq!(response["disabled_member_count"], 1);
        assert_eq!(response["removed_member_count"], 1);
        assert_eq!(response["role_count"], 4);
        assert_eq!(response["active_role_count"], 3);
        assert_eq!(response["disabled_role_count"], 1);
        assert_eq!(response["system_role_count"], 1);
        assert_eq!(response["custom_role_count"], 3);
        assert_eq!(response["available_permission_count"], 11);
        assert_eq!(response["member_role_assignment_count"], 6);
        assert_eq!(response["role_permission_grant_count"], 8);
        assert!(response.get("tenant").is_none());
        assert!(response.get("members").is_none());
    }
}
