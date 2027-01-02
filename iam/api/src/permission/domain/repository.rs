use iam_http::SnowflakeId;

#[derive(Debug, thiserror::Error)]
#[error("permission store unavailable")]
pub(crate) struct PermissionStoreError;

#[derive(Clone, Debug)]
pub(crate) struct PermissionSnapshot {
    pub resource_code: String,
    pub scope: String,
    pub action: String,
}

#[derive(Clone, Debug)]
pub(crate) struct SnapshotPolicy {
    pub domain: String,
    pub role_id: SnowflakeId,
    pub resource_code: String,
    pub action: String,
}

pub(crate) trait AuthorizationRepository {
    async fn find_active_permission(
        &mut self,
        permission_code: &str,
    ) -> Result<Option<PermissionSnapshot>, PermissionStoreError>;

    async fn active_role_ids_for_platform_user(
        &mut self,
        user_id: SnowflakeId,
    ) -> Result<Vec<SnowflakeId>, PermissionStoreError>;

    async fn active_role_ids_for_member(
        &mut self,
        tenant_id: SnowflakeId,
        member_id: SnowflakeId,
    ) -> Result<Vec<SnowflakeId>, PermissionStoreError>;

    async fn active_policies(
        &mut self,
        domain: &str,
    ) -> Result<Vec<SnapshotPolicy>, PermissionStoreError>;
}
