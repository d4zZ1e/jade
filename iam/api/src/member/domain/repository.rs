use crate::member::domain::error::MemberError;
use crate::member::domain::{Member, MemberFilter, MemberStatus};
use chrono::{DateTime, Utc};
use iam_http::SnowflakeId;

pub(crate) trait MemberRepository {
    async fn find_by_id(
        &mut self,
        tenant_id: SnowflakeId,
        member_id: SnowflakeId,
    ) -> Result<Option<Member>, MemberError>;

    async fn lock_by_id(
        &mut self,
        tenant_id: SnowflakeId,
        member_id: SnowflakeId,
    ) -> Result<Option<Member>, MemberError>;

    async fn lock_by_tenant_user(
        &mut self,
        tenant_id: SnowflakeId,
        user_id: SnowflakeId,
    ) -> Result<Option<Member>, MemberError>;

    async fn tenant_exists(&mut self, tenant_id: SnowflakeId) -> Result<bool, MemberError>;

    async fn resolve_active_membership(
        &mut self,
        tenant_id: SnowflakeId,
        user_id: SnowflakeId,
        require_active_user: bool,
    ) -> Result<Option<SnowflakeId>, MemberError>;

    async fn insert(
        &mut self,
        id: SnowflakeId,
        tenant_id: SnowflakeId,
        user_id: SnowflakeId,
        status: MemberStatus,
        now: DateTime<Utc>,
    ) -> Result<Member, MemberError>;

    async fn update_status(
        &mut self,
        tenant_id: SnowflakeId,
        member_id: SnowflakeId,
        status: MemberStatus,
        updated_at: DateTime<Utc>,
    ) -> Result<Option<Member>, MemberError>;

    async fn count(
        &mut self,
        tenant_id: SnowflakeId,
        filter: MemberFilter,
    ) -> Result<u64, MemberError>;

    async fn page(
        &mut self,
        tenant_id: SnowflakeId,
        filter: MemberFilter,
        sort: &[(&'static str, bool)],
        limit: i64,
        offset: i64,
    ) -> Result<Vec<Member>, MemberError>;
}
