use crate::resource::domain::error::ResourceError;
use crate::resource::domain::repository::ResourceRepository;
use crate::resource::domain::{Permission, ResourceScope};
use iam_database::PgConnection;
use iam_http::SnowflakeId;

#[cfg(test)]
pub(crate) async fn find_active_permission(
    connection: &mut PgConnection,
    code: &str,
) -> Result<Option<Permission>, ResourceError> {
    connection.find_active_permission_by_code(code).await
}

pub(crate) async fn find_active_permissions_by_codes(
    connection: &mut PgConnection,
    codes: &[&str],
) -> Result<Vec<Permission>, ResourceError> {
    connection.find_active_permissions_by_codes(codes).await
}

pub(crate) async fn find_permission_by_id(
    connection: &mut PgConnection,
    id: SnowflakeId,
) -> Result<Option<Permission>, ResourceError> {
    connection.find_permission_by_id(id).await
}

pub(crate) async fn list_active_permissions(
    connection: &mut PgConnection,
    scope: ResourceScope,
) -> Result<Vec<Permission>, ResourceError> {
    connection.list_active_permissions_by_scope(scope).await
}
