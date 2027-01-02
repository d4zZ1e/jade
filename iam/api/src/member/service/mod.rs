mod use_cases;

use crate::member::domain::error::MemberError;
use crate::member::domain::repository::MemberRepository;
use crate::member::domain::{Member, MemberFilter};
use iam_database::PgPool;
use iam_http::{PageRequest, Pagination, SnowflakeId, TenantContext};

pub use use_cases::MemberUseCases;

const MAX_PAGE_OFFSET: u64 = 100_000;
const MEMBER_SORT_COLUMNS: &[&str] = &["status", "created_at", "updated_at", "id"];

#[derive(Clone)]
pub struct MemberService {
    pool: PgPool,
}

impl MemberService {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// Trusted tenant-scoped read for tests and local bootstrap fixtures.
    /// No HTTP route reaches this helper and no platform permission implies it.
    pub async fn list_trusted(
        &self,
        tenant_id: SnowflakeId,
        filter: MemberFilter,
        page: PageRequest,
    ) -> Result<(Vec<Member>, Pagination), MemberError> {
        self.ensure_tenant_exists(tenant_id).await?;
        self.list_scoped(tenant_id, filter, page).await
    }

    pub async fn list_for_tenant(
        &self,
        context: &TenantContext,
        filter: MemberFilter,
        page: PageRequest,
    ) -> Result<(Vec<Member>, Pagination), MemberError> {
        self.list_scoped(context.tenant_id(), filter, page).await
    }

    /// Trusted tenant-scoped read for tests and local bootstrap fixtures.
    /// No HTTP route reaches this helper and no platform permission implies it.
    pub async fn get_trusted(
        &self,
        tenant_id: SnowflakeId,
        member_id: SnowflakeId,
    ) -> Result<Member, MemberError> {
        self.ensure_tenant_exists(tenant_id).await?;
        self.get_scoped(tenant_id, member_id).await
    }

    pub async fn get_for_tenant(
        &self,
        context: &TenantContext,
        member_id: SnowflakeId,
    ) -> Result<Member, MemberError> {
        self.get_scoped(context.tenant_id(), member_id).await
    }

    pub async fn resolve_active(
        &self,
        user_id: SnowflakeId,
        tenant_id: SnowflakeId,
    ) -> Result<SnowflakeId, MemberError> {
        self.resolve_active_membership_inner(user_id, tenant_id, true)
            .await
            .map_err(|_| MemberError::TenantAccessDenied)
    }

    pub(crate) async fn resolve_active_membership(
        &self,
        user_id: SnowflakeId,
        tenant_id: SnowflakeId,
    ) -> Result<SnowflakeId, MemberError> {
        self.resolve_active_membership_inner(user_id, tenant_id, false)
            .await
            .map_err(|_| MemberError::TenantAccessDenied)
    }

    async fn resolve_active_membership_inner(
        &self,
        user_id: SnowflakeId,
        tenant_id: SnowflakeId,
        require_active_user: bool,
    ) -> Result<SnowflakeId, ()> {
        let mut connection = self.pool.acquire().await.map_err(|_| ())?;
        connection
            .resolve_active_membership(tenant_id, user_id, require_active_user)
            .await
            .map_err(|_| ())?
            .ok_or(())
    }

    async fn ensure_tenant_exists(&self, tenant_id: SnowflakeId) -> Result<(), MemberError> {
        let mut connection = self.pool.acquire().await.map_err(|error| {
            crate::error::sql_error("member.acquire", error);
            MemberError::Internal
        })?;
        if connection.tenant_exists(tenant_id).await? {
            Ok(())
        } else {
            Err(MemberError::TenantNotFound)
        }
    }

    async fn get_scoped(
        &self,
        tenant_id: SnowflakeId,
        member_id: SnowflakeId,
    ) -> Result<Member, MemberError> {
        let mut connection = self.pool.acquire().await.map_err(|error| {
            crate::error::sql_error("member.acquire", error);
            MemberError::Internal
        })?;
        connection
            .find_by_id(tenant_id, member_id)
            .await?
            .ok_or(MemberError::NotFound)
    }

    async fn list_scoped(
        &self,
        tenant_id: SnowflakeId,
        filter: MemberFilter,
        page: PageRequest,
    ) -> Result<(Vec<Member>, Pagination), MemberError> {
        let offset = page
            .offset(MAX_PAGE_OFFSET)
            .map_err(MemberError::from_pagination)?;
        let sort = page
            .sort_columns(MEMBER_SORT_COLUMNS)
            .map_err(MemberError::from_pagination)?;
        let mut tx = self.pool.begin().await.map_err(|error| {
            crate::error::sql_error("member.begin", error);
            MemberError::Internal
        })?;
        let total = tx.count(tenant_id, filter).await?;
        let members = tx
            .page(
                tenant_id,
                filter,
                &sort,
                i64::from(page.page_size),
                i64::try_from(offset).map_err(|_| {
                    crate::error::internal("member.service");
                    MemberError::Internal
                })?,
            )
            .await?;
        tx.commit().await.map_err(|error| {
            crate::error::sql_error("member.commit", error);
            MemberError::Internal
        })?;
        Ok((members, page.pagination(total)))
    }
}
