use crate::user::domain::error::UserError;
use crate::user::domain::repository::UserRepository;
use crate::user::domain::{User, normalize_username};
use iam_database::PgConnection;
use iam_http::SnowflakeId;

pub(crate) fn normalize_authentication_username(raw: &str) -> Result<String, UserError> {
    normalize_username(raw).map_err(UserError::from)
}

pub(crate) async fn find_by_id(
    connection: &mut PgConnection,
    id: SnowflakeId,
) -> Result<Option<User>, UserError> {
    connection.find_by_id(id).await
}

pub(crate) async fn find_by_normalized_username(
    connection: &mut PgConnection,
    username: &str,
) -> Result<Option<User>, UserError> {
    connection.find_by_username(username).await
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
    connection.lock_by_id(id).await?.ok_or(UserError::NotFound)
}
