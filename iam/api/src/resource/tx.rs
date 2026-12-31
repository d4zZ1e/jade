use super::{
    domain::{Permission, ResourceScope},
    error::ResourceError,
    repository,
};
use iam_database::PgConnection;
use iam_http::SnowflakeId;

#[cfg(test)]
pub(crate) async fn find_active_permission(
    connection: &mut PgConnection,
    code: &str,
) -> Result<Option<Permission>, ResourceError> {
    repository::find_active_permission_by_code(connection, code)
        .await
        .map_err(Into::into)
}

pub(crate) async fn find_active_permissions_by_codes(
    connection: &mut PgConnection,
    codes: &[&str],
) -> Result<Vec<Permission>, ResourceError> {
    repository::find_active_permissions_by_codes(connection, codes)
        .await
        .map_err(Into::into)
}

pub(crate) async fn find_permission_by_id(
    connection: &mut PgConnection,
    id: SnowflakeId,
) -> Result<Option<Permission>, ResourceError> {
    repository::find_permission_by_id(connection, id)
        .await
        .map_err(Into::into)
}

pub(crate) async fn list_active_permissions(
    connection: &mut PgConnection,
    scope: ResourceScope,
) -> Result<Vec<Permission>, ResourceError> {
    repository::list_active_permissions_by_scope(connection, scope)
        .await
        .map_err(Into::into)
}
