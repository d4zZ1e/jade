use crate::tenant::domain::error::TenantError;
use crate::tenant::domain::{Tenant, TenantFilter, TenantStatus};
use chrono::{DateTime, Utc};
use iam_http::SnowflakeId;

pub(crate) trait TenantRepository {
    async fn find_by_id(&mut self, id: SnowflakeId) -> Result<Option<Tenant>, TenantError>;

    async fn lock_by_id(&mut self, id: SnowflakeId) -> Result<Option<Tenant>, TenantError>;

    async fn insert(
        &mut self,
        id: SnowflakeId,
        code: &str,
        name: &str,
        status: TenantStatus,
        now: DateTime<Utc>,
    ) -> Result<Tenant, TenantError>;

    async fn update(
        &mut self,
        id: SnowflakeId,
        name: &str,
        status: TenantStatus,
        updated_at: DateTime<Utc>,
    ) -> Result<Option<Tenant>, TenantError>;

    async fn count(&mut self, filter: TenantFilter) -> Result<u64, TenantError>;

    async fn list_ids(&mut self) -> Result<Vec<SnowflakeId>, TenantError>;

    async fn page(
        &mut self,
        filter: TenantFilter,
        sort: &[(&'static str, bool)],
        limit: i64,
        offset: i64,
    ) -> Result<Vec<Tenant>, TenantError>;
}
