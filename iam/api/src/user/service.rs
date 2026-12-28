use super::{
    domain::{NewUser, User, UserChanges, UserFilter, UserStatus},
    error::UserError,
    repository,
};
use crate::{ActorType, AuditActor, AuditEvent, AuditResult, AuditService};
use chrono::Utc;
use iam_core::{SnowflakeGenerator, SnowflakeId};
use iam_database::{PgConnection, PgPool};
use iam_http::{PageRequest, Pagination};
use serde_json::json;
use std::sync::Arc;

const MAX_PAGE_OFFSET: u64 = 100_000;
const USER_SORT_COLUMNS: &[&str] = &[
    "username",
    "email",
    "status",
    "created_at",
    "updated_at",
    "id",
];

#[derive(Clone)]
pub struct UserService {
    pool: PgPool,
    ids: Arc<SnowflakeGenerator>,
    audit: AuditService,
}

impl UserService {
    pub fn new(pool: PgPool, ids: Arc<SnowflakeGenerator>, audit: AuditService) -> Self {
        Self { pool, ids, audit }
    }

    pub async fn create(&self, input: NewUser, actor: AuditActor) -> Result<User, UserError> {
        let input = match input.normalized() {
            Ok(input) => input,
            Err(issue) => {
                let error = UserError::from(issue);
                self.record_failure(
                    actor,
                    "user.create",
                    None,
                    None,
                    Some(UserStatus::Active.as_str()),
                    &error,
                )
                .await;
                return Err(error);
            }
        };
        let user_id = self.next_id()?;
        let audit_id = self.next_id()?;
        let now = Utc::now();
        let mut tx = self.pool.begin().await.map_err(|_| UserError::Internal)?;
        let user = match repository::insert(
            &mut tx,
            user_id,
            &input.username,
            &input.email,
            input.display_name.as_deref(),
            UserStatus::Active,
            now,
        )
        .await
        {
            Ok(user) => user,
            Err(error) => {
                let _ = tx.rollback().await;
                let error = UserError::from(error);
                self.record_failure(
                    actor,
                    "user.create",
                    None,
                    None,
                    Some(UserStatus::Active.as_str()),
                    &error,
                )
                .await;
                return Err(error);
            }
        };
        let event = AuditEvent {
            id: audit_id,
            request_id: actor.request_id,
            tenant_id: None,
            actor_type: ActorType::Platform,
            actor_id: Some(actor.actor_id),
            action: "user.create".into(),
            resource_type: "user".into(),
            resource_id: Some(user.id),
            before_data: None,
            after_data: Some(json!({"status": user.status.as_str()})),
            result: AuditResult::Success,
            failure_reason: None,
            created_at: now,
        };
        if self.audit.record_success(&mut tx, &event).await.is_err() {
            let _ = tx.rollback().await;
            let error = UserError::Internal;
            self.record_failure(
                actor,
                "user.create",
                Some(user.id),
                None,
                Some(user.status.as_str()),
                &error,
            )
            .await;
            return Err(error);
        }
        if tx.commit().await.is_err() {
            let error = UserError::Internal;
            self.record_failure(
                actor,
                "user.create",
                Some(user.id),
                None,
                Some(user.status.as_str()),
                &error,
            )
            .await;
            return Err(error);
        }
        Ok(user)
    }

    pub async fn get(&self, id: SnowflakeId) -> Result<User, UserError> {
        let mut connection = self.pool.acquire().await.map_err(|_| UserError::Internal)?;
        repository::find_by_id(&mut connection, id)
            .await?
            .ok_or(UserError::NotFound)
    }

    pub async fn list(
        &self,
        filter: UserFilter,
        page: PageRequest,
    ) -> Result<(Vec<User>, Pagination), UserError> {
        let offset = page
            .offset(MAX_PAGE_OFFSET)
            .map_err(UserError::from_pagination)?;
        let sort = page
            .sort_columns(USER_SORT_COLUMNS)
            .map_err(UserError::from_pagination)?;
        let mut tx = self.pool.begin().await.map_err(|_| UserError::Internal)?;
        let total = repository::count(&mut tx, filter).await?;
        let users = repository::page(
            &mut tx,
            filter,
            &sort,
            i64::from(page.page_size),
            i64::try_from(offset).map_err(|_| UserError::Internal)?,
        )
        .await?;
        tx.commit().await.map_err(|_| UserError::Internal)?;
        Ok((users, page.pagination(total)))
    }

    pub async fn update(
        &self,
        id: SnowflakeId,
        changes: UserChanges,
        actor: AuditActor,
    ) -> Result<User, UserError> {
        let requested_status = changes.status.map(UserStatus::as_str);
        let changes = match changes.normalized() {
            Ok(changes) => changes,
            Err(issue) => {
                let error = UserError::from(issue);
                self.record_failure(
                    actor,
                    "user.update",
                    Some(id),
                    None,
                    requested_status,
                    &error,
                )
                .await;
                return Err(error);
            }
        };
        let audit_id = self.next_id()?;
        let mut tx = self.pool.begin().await.map_err(|_| UserError::Internal)?;
        let mut user = match repository::lock_by_id(&mut tx, id).await {
            Ok(Some(user)) => user,
            Ok(None) => {
                let _ = tx.rollback().await;
                let error = UserError::NotFound;
                self.record_failure(
                    actor,
                    "user.update",
                    Some(id),
                    None,
                    requested_status,
                    &error,
                )
                .await;
                return Err(error);
            }
            Err(error) => {
                let _ = tx.rollback().await;
                let error = UserError::from(error);
                self.record_failure(
                    actor,
                    "user.update",
                    Some(id),
                    None,
                    requested_status,
                    &error,
                )
                .await;
                return Err(error);
            }
        };
        let before_status = user.status.as_str();
        user.apply_changes(&changes);
        let after_status = user.status.as_str();
        let now = Utc::now();
        let updated = match repository::update(
            &mut tx,
            id,
            &user.email,
            user.display_name.as_deref(),
            user.status,
            now,
        )
        .await
        {
            Ok(Some(updated)) => updated,
            Ok(None) => {
                let _ = tx.rollback().await;
                let error = UserError::NotFound;
                self.record_failure(
                    actor,
                    "user.update",
                    Some(id),
                    Some(before_status),
                    Some(after_status),
                    &error,
                )
                .await;
                return Err(error);
            }
            Err(error) => {
                let _ = tx.rollback().await;
                let error = UserError::from(error);
                self.record_failure(
                    actor,
                    "user.update",
                    Some(id),
                    Some(before_status),
                    Some(after_status),
                    &error,
                )
                .await;
                return Err(error);
            }
        };
        let event = AuditEvent {
            id: audit_id,
            request_id: actor.request_id,
            tenant_id: None,
            actor_type: ActorType::Platform,
            actor_id: Some(actor.actor_id),
            action: "user.update".into(),
            resource_type: "user".into(),
            resource_id: Some(updated.id),
            before_data: Some(json!({"status": before_status})),
            after_data: Some(json!({"status": after_status})),
            result: AuditResult::Success,
            failure_reason: None,
            created_at: now,
        };
        if self.audit.record_success(&mut tx, &event).await.is_err() {
            let _ = tx.rollback().await;
            let error = UserError::Internal;
            self.record_failure(
                actor,
                "user.update",
                Some(id),
                Some(before_status),
                Some(after_status),
                &error,
            )
            .await;
            return Err(error);
        }
        if tx.commit().await.is_err() {
            let error = UserError::Internal;
            self.record_failure(
                actor,
                "user.update",
                Some(id),
                Some(before_status),
                Some(after_status),
                &error,
            )
            .await;
            return Err(error);
        }
        Ok(updated)
    }

    pub async fn lock_existing(
        &self,
        connection: &mut PgConnection,
        id: SnowflakeId,
    ) -> Result<User, UserError> {
        repository::lock_by_id(connection, id)
            .await?
            .ok_or(UserError::NotFound)
    }

    fn next_id(&self) -> Result<SnowflakeId, UserError> {
        self.ids.next_id().map_err(|_| UserError::Internal)
    }

    #[allow(clippy::too_many_arguments)]
    async fn record_failure(
        &self,
        actor: AuditActor,
        action: &'static str,
        resource_id: Option<SnowflakeId>,
        before_status: Option<&'static str>,
        after_status: Option<&'static str>,
        error: &UserError,
    ) {
        let Ok(id) = self.ids.next_id() else {
            return;
        };
        let event = AuditEvent {
            id,
            request_id: actor.request_id,
            tenant_id: None,
            actor_type: ActorType::Platform,
            actor_id: Some(actor.actor_id),
            action: action.into(),
            resource_type: "user".into(),
            resource_id,
            before_data: before_status.map(|status| json!({"status": status})),
            after_data: after_status.map(|status| json!({"status": status})),
            result: AuditResult::Failure,
            failure_reason: Some(error.failure_reason()),
            created_at: Utc::now(),
        };
        let _ = self.audit.record_failure(&event).await;
    }
}
