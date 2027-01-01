use super::{domain::TenantOverview, error::OverviewError, repository};
use iam_database::PgPool;
use iam_http::TenantContext;

#[derive(Clone)]
pub struct OverviewService {
    pool: PgPool,
}

impl OverviewService {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn get_for_tenant(
        &self,
        context: &TenantContext,
    ) -> Result<TenantOverview, OverviewError> {
        let mut connection = self.pool.acquire().await.map_err(|error| {
            crate::error::sql_error("overview.acquire", error);
            OverviewError::Internal
        })?;
        repository::find_by_tenant(&mut connection, context.tenant_id())
            .await?
            .ok_or(OverviewError::NotFound)
    }
}
