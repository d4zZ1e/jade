use crate::user::domain::error::UserError;
use crate::user::domain::{User, UserFilter, UserStatus};
use chrono::{DateTime, Utc};
use iam_http::SnowflakeId;

pub(crate) trait UserRepository {
    async fn find_by_id(&mut self, id: SnowflakeId) -> Result<Option<User>, UserError>;

    async fn find_by_username(&mut self, username: &str) -> Result<Option<User>, UserError>;

    async fn lock_by_id(&mut self, id: SnowflakeId) -> Result<Option<User>, UserError>;

    async fn insert(
        &mut self,
        id: SnowflakeId,
        username: &str,
        email: &str,
        display_name: Option<&str>,
        status: UserStatus,
        now: DateTime<Utc>,
    ) -> Result<User, UserError>;

    async fn update(
        &mut self,
        id: SnowflakeId,
        email: &str,
        display_name: Option<&str>,
        status: UserStatus,
        updated_at: DateTime<Utc>,
    ) -> Result<Option<User>, UserError>;

    async fn count(&mut self, filter: UserFilter) -> Result<u64, UserError>;

    async fn page(
        &mut self,
        filter: UserFilter,
        sort: &[(&'static str, bool)],
        limit: i64,
        offset: i64,
    ) -> Result<Vec<User>, UserError>;
}
