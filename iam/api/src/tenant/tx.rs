use super::{domain::Tenant, error::TenantError, repository};
use iam_database::PgConnection;
use iam_http::SnowflakeId;

pub(crate) async fn exists(
    connection: &mut PgConnection,
    id: SnowflakeId,
) -> Result<bool, TenantError> {
    repository::find_by_id(connection, id)
        .await
        .map(|tenant| tenant.is_some())
        .map_err(Into::into)
}

pub(crate) async fn list_ids(
    connection: &mut PgConnection,
) -> Result<Vec<SnowflakeId>, TenantError> {
    repository::list_ids(connection).await.map_err(Into::into)
}

pub(crate) async fn lock_existing(
    connection: &mut PgConnection,
    id: SnowflakeId,
) -> Result<Tenant, TenantError> {
    repository::lock_by_id(connection, id)
        .await?
        .ok_or(TenantError::NotFound)
}
