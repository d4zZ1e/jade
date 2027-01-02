pub(crate) mod error;
pub(crate) mod repository;

use crate::TenantStatus;
use chrono::{DateTime, Utc};
use iam_http::SnowflakeId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TenantOverview {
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
