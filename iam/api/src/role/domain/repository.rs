use crate::resource::{Permission, ResourceScope};
use crate::role::domain::error::RoleError;
use crate::role::domain::{Role, RoleFilter, RoleStatus};
use chrono::{DateTime, Utc};
use iam_http::SnowflakeId;

pub(crate) trait RoleRepository {
    async fn find_by_id(
        &mut self,
        domain: &str,
        id: SnowflakeId,
    ) -> Result<Option<Role>, RoleError>;

    async fn lock_by_id(
        &mut self,
        domain: &str,
        id: SnowflakeId,
    ) -> Result<Option<Role>, RoleError>;

    async fn find_by_code(&mut self, domain: &str, code: &str) -> Result<Option<Role>, RoleError>;

    #[allow(clippy::too_many_arguments)]
    async fn insert(
        &mut self,
        id: SnowflakeId,
        tenant_id: Option<SnowflakeId>,
        domain: &str,
        code: &str,
        name: &str,
        description: Option<&str>,
        is_system: bool,
        version: i64,
        now: DateTime<Utc>,
    ) -> Result<Role, RoleError>;

    #[allow(clippy::too_many_arguments)]
    async fn update(
        &mut self,
        domain: &str,
        id: SnowflakeId,
        expected_version: i64,
        name: &str,
        description: Option<&str>,
        status: RoleStatus,
        now: DateTime<Utc>,
    ) -> Result<Option<Role>, RoleError>;

    async fn delete(
        &mut self,
        domain: &str,
        id: SnowflakeId,
        expected_version: i64,
    ) -> Result<bool, RoleError>;

    async fn count(&mut self, domain: &str, filter: &RoleFilter) -> Result<u64, RoleError>;

    async fn page(
        &mut self,
        domain: &str,
        filter: &RoleFilter,
        sort: &[(&'static str, bool)],
        limit: i64,
        offset: i64,
    ) -> Result<Vec<Role>, RoleError>;

    #[allow(clippy::too_many_arguments)]
    async fn insert_role_permission(
        &mut self,
        id: SnowflakeId,
        tenant_id: Option<SnowflakeId>,
        domain: &str,
        role_id: SnowflakeId,
        permission_id: SnowflakeId,
        granted_by: SnowflakeId,
        now: DateTime<Utc>,
    ) -> Result<bool, RoleError>;

    async fn delete_role_permission(
        &mut self,
        domain: &str,
        role_id: SnowflakeId,
        permission_id: SnowflakeId,
    ) -> Result<bool, RoleError>;

    async fn delete_role_permissions_for_role(
        &mut self,
        domain: &str,
        role_id: SnowflakeId,
    ) -> Result<u64, RoleError>;

    async fn list_role_permissions(
        &mut self,
        domain: &str,
        role_id: SnowflakeId,
        scope: ResourceScope,
    ) -> Result<Vec<Permission>, RoleError>;

    async fn list_role_permission_ids(
        &mut self,
        domain: &str,
        role_id: SnowflakeId,
    ) -> Result<Vec<SnowflakeId>, RoleError>;

    async fn count_assignments_for_role(
        &mut self,
        domain: &str,
        role_id: SnowflakeId,
    ) -> Result<i64, RoleError>;

    #[allow(clippy::too_many_arguments)]
    async fn insert_member_role(
        &mut self,
        id: SnowflakeId,
        tenant_id: SnowflakeId,
        domain: &str,
        member_id: SnowflakeId,
        role_id: SnowflakeId,
        assigned_by: SnowflakeId,
        now: DateTime<Utc>,
    ) -> Result<bool, RoleError>;

    async fn delete_member_role(
        &mut self,
        tenant_id: SnowflakeId,
        member_id: SnowflakeId,
        role_id: SnowflakeId,
    ) -> Result<bool, RoleError>;

    #[allow(clippy::too_many_arguments)]
    async fn insert_platform_user_role(
        &mut self,
        id: SnowflakeId,
        user_id: SnowflakeId,
        domain: &str,
        role_id: SnowflakeId,
        assigned_by: SnowflakeId,
        now: DateTime<Utc>,
    ) -> Result<bool, RoleError>;

    async fn delete_platform_user_role(
        &mut self,
        user_id: SnowflakeId,
        role_id: SnowflakeId,
    ) -> Result<bool, RoleError>;

    async fn list_member_roles(
        &mut self,
        domain: &str,
        tenant_id: SnowflakeId,
        member_id: SnowflakeId,
    ) -> Result<Vec<Role>, RoleError>;

    async fn list_platform_user_roles(
        &mut self,
        user_id: SnowflakeId,
    ) -> Result<Vec<Role>, RoleError>;

    #[cfg(test)]
    async fn active_role_ids_for_member(
        &mut self,
        tenant_id: SnowflakeId,
        member_id: SnowflakeId,
    ) -> Result<Vec<SnowflakeId>, RoleError>;

    async fn has_active_platform_role(&mut self, user_id: SnowflakeId) -> Result<bool, RoleError>;

    #[allow(clippy::too_many_arguments)]
    async fn upsert_system_role(
        &mut self,
        id: SnowflakeId,
        tenant_id: Option<SnowflakeId>,
        domain: &str,
        code: &str,
        name: &str,
        description: Option<&str>,
        now: DateTime<Utc>,
    ) -> Result<(Role, bool), RoleError>;
}
