use super::{
    domain::{User, normalize_username},
    error::UserError,
    repository,
};
use iam_database::PgConnection;
use iam_http::SnowflakeId;

pub(crate) fn normalize_authentication_username(raw: &str) -> Result<String, UserError> {
    normalize_username(raw).map_err(UserError::from)
}

pub(crate) async fn find_by_id(
    connection: &mut PgConnection,
    id: SnowflakeId,
) -> Result<Option<User>, UserError> {
    repository::find_by_id(connection, id)
        .await
        .map_err(Into::into)
}

pub(crate) async fn find_by_normalized_username(
    connection: &mut PgConnection,
    username: &str,
) -> Result<Option<User>, UserError> {
    repository::find_by_username(connection, username)
        .await
        .map_err(Into::into)
}

pub(crate) async fn exists(
    connection: &mut PgConnection,
    id: SnowflakeId,
) -> Result<bool, UserError> {
    find_by_id(connection, id).await.map(|user| user.is_some())
}

pub(crate) async fn lock_existing(
    connection: &mut PgConnection,
    id: SnowflakeId,
) -> Result<User, UserError> {
    repository::lock_by_id(connection, id)
        .await?
        .ok_or(UserError::NotFound)
}
