use super::{
    domain::{NewUser, User, UserChanges, UserFilter, UserStatus, normalize_username},
    error::UserError,
    repository,
};
use crate::{ActorType, AuditActor, AuditEvent, AuditResult, AuditService};
use chrono::Utc;
use iam_database::{PgConnection, PgPool};
use iam_http::{PageRequest, Pagination};
use iam_http::{SnowflakeGenerator, SnowflakeId};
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
        let mut tx = self.pool.begin().await.map_err(|error| {
            crate::error::sql_error("user.begin", error);
            UserError::Internal
        })?;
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
            crate::error::internal("user.service");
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
        if let Err(error) = tx.commit().await {
            crate::error::sql_error("user.commit", error);
            crate::error::internal("user.service");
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
        let mut connection = self.pool.acquire().await.map_err(|error| {
            crate::error::sql_error("user.acquire", error);
            UserError::Internal
        })?;
        repository::find_by_id(&mut connection, id)
            .await?
            .ok_or(UserError::NotFound)
    }

    pub(crate) fn normalize_authentication_username(raw: &str) -> Result<String, UserError> {
        normalize_username(raw).map_err(UserError::from)
    }

    pub(crate) async fn find_by_normalized_username(
        &self,
        username: &str,
    ) -> Result<Option<User>, UserError> {
        let mut connection = self.pool.acquire().await.map_err(|error| {
            crate::error::sql_error("user.acquire", error);
            UserError::Internal
        })?;
        repository::find_by_username(&mut connection, username)
            .await
            .map_err(Into::into)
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
        let mut tx = self.pool.begin().await.map_err(|error| {
            crate::error::sql_error("user.begin", error);
            UserError::Internal
        })?;
        let total = repository::count(&mut tx, filter).await?;
        let users = repository::page(
            &mut tx,
            filter,
            &sort,
            i64::from(page.page_size),
            i64::try_from(offset).map_err(|_| {
                crate::error::internal("user.service");
                UserError::Internal
            })?,
        )
        .await?;
        tx.commit().await.map_err(|error| {
            crate::error::sql_error("user.commit", error);
            UserError::Internal
        })?;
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
        let mut tx = self.pool.begin().await.map_err(|error| {
            crate::error::sql_error("user.begin", error);
            UserError::Internal
        })?;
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
            crate::error::internal("user.service");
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
        if let Err(error) = tx.commit().await {
            crate::error::sql_error("user.commit", error);
            crate::error::internal("user.service");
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
        self.ids.next_id().map_err(|_| {
            crate::error::internal("user.service");
            UserError::Internal
        })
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AuditService;
    use iam_http::RequestId;

    #[sqlx::test(migrator = "iam_database::MIGRATOR")]
    async fn normalized_lookup_finds_active_disabled_and_missing_users(pool: PgPool) {
        let ids = Arc::new(SnowflakeGenerator::new(61).unwrap());
        let audit = AuditService::new(pool.clone());
        let service = UserService::new(pool, ids.clone(), audit);
        let actor = AuditActor {
            request_id: RequestId::now_v7(),
            actor_id: ids.next_id().unwrap(),
        };
        let created = service
            .create(
                NewUser {
                    username: " Alice.Authentication ".into(),
                    email: "alice.authentication@example.com".into(),
                    display_name: None,
                },
                actor,
            )
            .await
            .unwrap();
        let normalized =
            UserService::normalize_authentication_username("  ALICE.AUTHENTICATION ").unwrap();
        assert_eq!(normalized, "alice.authentication");
        assert_eq!(
            service
                .find_by_normalized_username(&normalized)
                .await
                .unwrap()
                .unwrap(),
            created
        );
        let disabled = service
            .update(
                created.id,
                UserChanges {
                    status: Some(UserStatus::Disabled),
                    ..Default::default()
                },
                actor,
            )
            .await
            .unwrap();
        assert_eq!(disabled.status, UserStatus::Disabled);
        assert_eq!(
            service
                .find_by_normalized_username(&normalized)
                .await
                .unwrap()
                .unwrap()
                .status,
            UserStatus::Disabled
        );
        assert!(
            service
                .find_by_normalized_username("nobody.here")
                .await
                .unwrap()
                .is_none()
        );
    }
}
