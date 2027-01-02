use crate::tenant::domain::Tenant;
use crate::tenant::domain::error::TenantError;
use crate::tenant::domain::repository::TenantRepository;
use iam_database::PgConnection;
use iam_http::SnowflakeId;

pub(crate) async fn exists(
    connection: &mut PgConnection,
    id: SnowflakeId,
) -> Result<bool, TenantError> {
    connection
        .find_by_id(id)
        .await
        .map(|tenant| tenant.is_some())
}

pub(crate) async fn list_ids(
    connection: &mut PgConnection,
) -> Result<Vec<SnowflakeId>, TenantError> {
    connection.list_ids().await
}

pub(crate) async fn lock_existing(
    connection: &mut PgConnection,
    id: SnowflakeId,
) -> Result<Tenant, TenantError> {
    connection
        .lock_by_id(id)
        .await?
        .ok_or(TenantError::NotFound)
}
