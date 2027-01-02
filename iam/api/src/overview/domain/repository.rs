use crate::overview::domain::TenantOverview;
use crate::overview::domain::error::OverviewError;
use iam_http::SnowflakeId;

pub(crate) trait OverviewRepository {
    async fn find_by_tenant(
        &mut self,
        tenant_id: SnowflakeId,
    ) -> Result<Option<TenantOverview>, OverviewError>;
}
