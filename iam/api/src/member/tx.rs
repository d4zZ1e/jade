use super::{
    domain::{Member, MemberStatus, TransitionOutcome},
    error::MemberError,
    repository,
};
use chrono::{DateTime, Utc};
use iam_database::PgConnection;
use iam_http::SnowflakeId;

pub(crate) enum StatusUpdate {
    Unchanged(Member),
    Changed(Member),
}

pub(crate) async fn lock_existing(
    connection: &mut PgConnection,
    tenant_id: SnowflakeId,
    member_id: SnowflakeId,
) -> Result<Member, MemberError> {
    repository::lock_by_id(connection, tenant_id, member_id)
        .await?
        .ok_or(MemberError::NotFound)
}

pub(crate) async fn lock_by_tenant_user(
    connection: &mut PgConnection,
    tenant_id: SnowflakeId,
    user_id: SnowflakeId,
) -> Result<Option<Member>, MemberError> {
    repository::lock_by_tenant_user(connection, tenant_id, user_id)
        .await
        .map_err(Into::into)
}

pub(crate) async fn resolve_active_membership(
    connection: &mut PgConnection,
    tenant_id: SnowflakeId,
    user_id: SnowflakeId,
    require_active_user: bool,
) -> Result<Option<SnowflakeId>, MemberError> {
    repository::resolve_active_membership(connection, tenant_id, user_id, require_active_user)
        .await
        .map_err(Into::into)
}

pub(crate) async fn insert_active(
    connection: &mut PgConnection,
    member_id: SnowflakeId,
    tenant_id: SnowflakeId,
    user_id: SnowflakeId,
    now: DateTime<Utc>,
) -> Result<Member, MemberError> {
    repository::insert(
        connection,
        member_id,
        tenant_id,
        user_id,
        MemberStatus::Active,
        now,
    )
    .await
    .map_err(Into::into)
}

pub(crate) async fn change_status(
    connection: &mut PgConnection,
    member: Member,
    target: MemberStatus,
    now: DateTime<Utc>,
) -> Result<StatusUpdate, MemberError> {
    match member.transition(target) {
        Ok(TransitionOutcome::Unchanged) => Ok(StatusUpdate::Unchanged(member)),
        Ok(TransitionOutcome::Changed(status)) => {
            repository::update_status(connection, member.tenant_id, member.id, status, now)
                .await?
                .map(StatusUpdate::Changed)
                .ok_or(MemberError::NotFound)
        }
        Err(_) => Err(MemberError::InvalidTransition),
    }
}

pub(crate) async fn restore(
    connection: &mut PgConnection,
    member: Member,
    now: DateTime<Utc>,
) -> Result<StatusUpdate, MemberError> {
    match member.restore() {
        Ok(TransitionOutcome::Changed(status)) => {
            repository::update_status(connection, member.tenant_id, member.id, status, now)
                .await?
                .map(StatusUpdate::Changed)
                .ok_or(MemberError::NotFound)
        }
        Ok(TransitionOutcome::Unchanged) | Err(_) => Err(MemberError::InvalidTransition),
    }
}
