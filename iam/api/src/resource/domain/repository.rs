use crate::resource::domain::error::ResourceError;
use crate::resource::domain::{
    Permission, PermissionFilter, Resource, ResourceFilter, ResourceScope,
};
use chrono::{DateTime, Utc};
use iam_http::SnowflakeId;

#[derive(Debug)]
pub(crate) struct UpsertOutcome<T> {
    pub value: T,
    pub changed: bool,
}

pub(crate) trait ResourceRepository {
    #[allow(clippy::too_many_arguments)]
    async fn upsert_resource(
        &mut self,
        id: SnowflakeId,
        code: &str,
        name: &str,
        scope: ResourceScope,
        description: Option<&str>,
        now: DateTime<Utc>,
    ) -> Result<UpsertOutcome<Resource>, ResourceError>;

    async fn disable_missing_resources(
        &mut self,
        keep_codes: &[String],
        now: DateTime<Utc>,
    ) -> Result<Vec<Resource>, ResourceError>;

    async fn count_resources(&mut self, filter: &ResourceFilter) -> Result<u64, ResourceError>;

    async fn page_resources(
        &mut self,
        filter: &ResourceFilter,
        sort: &[(&'static str, bool)],
        limit: i64,
        offset: i64,
    ) -> Result<Vec<Resource>, ResourceError>;

    #[cfg(test)]
    async fn find_permission_by_code(
        &mut self,
        code: &str,
    ) -> Result<Option<Permission>, ResourceError>;

    async fn find_permission_by_id(
        &mut self,
        id: SnowflakeId,
    ) -> Result<Option<Permission>, ResourceError>;

    #[cfg(test)]
    async fn find_active_permission_by_id(
        &mut self,
        id: SnowflakeId,
    ) -> Result<Option<Permission>, ResourceError>;

    async fn find_active_permission_by_code(
        &mut self,
        code: &str,
    ) -> Result<Option<Permission>, ResourceError>;

    async fn find_active_permissions_by_codes(
        &mut self,
        codes: &[&str],
    ) -> Result<Vec<Permission>, ResourceError>;

    #[allow(clippy::too_many_arguments)]
    async fn upsert_permission(
        &mut self,
        id: SnowflakeId,
        resource_id: SnowflakeId,
        action: &str,
        code: &str,
        description: Option<&str>,
        now: DateTime<Utc>,
    ) -> Result<UpsertOutcome<Permission>, ResourceError>;

    async fn disable_missing_permissions(
        &mut self,
        keep_codes: &[String],
        now: DateTime<Utc>,
    ) -> Result<Vec<Permission>, ResourceError>;

    async fn count_permissions(&mut self, filter: &PermissionFilter) -> Result<u64, ResourceError>;

    async fn page_permissions(
        &mut self,
        filter: &PermissionFilter,
        sort: &[(&'static str, bool)],
        limit: i64,
        offset: i64,
    ) -> Result<Vec<Permission>, ResourceError>;

    async fn list_active_permissions_by_scope(
        &mut self,
        scope: ResourceScope,
    ) -> Result<Vec<Permission>, ResourceError>;
}
