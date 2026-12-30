use crate::credential::{tx as credential_tx, validate_password};
use crate::{
    ActorType, AuditActor, AuditEvent, AuditResult, AuditService, CredentialError,
    CredentialMetadata, UserStatus,
};
use chrono::{DateTime, Utc};
use iam_database::PgPool;
use iam_http::{RequestId, SnowflakeGenerator, SnowflakeId};
use secrecy::SecretString;
use serde_json::json;
use std::sync::Arc;

#[derive(Clone)]
pub struct CredentialUseCases {
    pool: PgPool,
    ids: Arc<SnowflakeGenerator>,
    audit: AuditService,
    credentials: crate::CredentialService,
}

impl CredentialUseCases {
    pub fn new(pool: PgPool, ids: Arc<SnowflakeGenerator>, audit: AuditService) -> Self {
        let credentials = crate::CredentialService::new(pool.clone());
        Self {
            pool,
            ids,
            audit,
            credentials,
        }
    }

    pub async fn get_password_metadata(
        &self,
        user_id: SnowflakeId,
    ) -> Result<CredentialMetadata, CredentialError> {
        self.credentials.get_password_metadata(user_id).await
    }

    pub async fn verify_password(
        &self,
        user_id: SnowflakeId,
        secret: SecretString,
    ) -> Result<Option<bool>, CredentialError> {
        self.credentials.verify_password(user_id, secret).await
    }

    pub async fn initialize_initial_admin_password(
        &self,
        secret: SecretString,
    ) -> Result<(CredentialMetadata, bool), CredentialError> {
        let request_id = RequestId::now_v7();
        let mut target_id = None;
        let result = async {
            validate_password(&secret)?;
            let user = {
                let mut connection = self.pool.acquire().await.map_err(|error| {
                    crate::error::sql_error("credential.acquire", error);
                    CredentialError::Internal
                })?;
                crate::user::tx::find_by_normalized_username(&mut connection, "platform.admin")
                    .await
                    .map_err(CredentialError::from_user_error)?
                    .ok_or(CredentialError::NotFound)?
            };
            target_id = Some(user.id);
            let credential_hash = credential_tx::hash_password(secret).await?;
            let mut tx = self.pool.begin().await.map_err(|error| {
                crate::error::sql_error("credential.begin", error);
                CredentialError::Internal
            })?;
            let outcome = async {
                let locked = crate::user::tx::lock_existing(&mut tx, user.id)
                    .await
                    .map_err(CredentialError::from_user_error)?;
                if locked.username != "platform.admin" || locked.status != UserStatus::Active {
                    return Err(CredentialError::NotFound);
                }
                if let Some(existing) = credential_tx::find_password(&mut tx, user.id).await? {
                    return Ok((existing.metadata(), false));
                }
                let now = Utc::now();
                let credential = credential_tx::insert_password(
                    &mut tx,
                    self.next_id()?,
                    user.id,
                    &credential_hash,
                    now,
                )
                .await?;
                let metadata = credential.metadata();
                let event = AuditEvent {
                    id: self.next_id()?,
                    request_id,
                    tenant_id: None,
                    actor_type: ActorType::System,
                    actor_id: None,
                    action: "credential.set".into(),
                    resource_type: "credential".into(),
                    resource_id: Some(metadata.id),
                    before_data: None,
                    after_data: Some(json!({"code": user.id.to_string(), "status": "created"})),
                    result: AuditResult::Success,
                    failure_reason: None,
                    created_at: now,
                };
                self.audit
                    .record_success(&mut tx, &event)
                    .await
                    .map_err(|_| {
                        crate::error::internal("credential.service");
                        CredentialError::Internal
                    })?;
                Ok((metadata, true))
            }
            .await;
            match outcome {
                Ok(value) => {
                    tx.commit().await.map_err(|error| {
                        crate::error::sql_error("credential.commit", error);
                        CredentialError::Internal
                    })?;
                    Ok(value)
                }
                Err(error) => {
                    tx.rollback().await.map_err(|_| {
                        crate::error::internal("credential.service");
                        CredentialError::Internal
                    })?;
                    Err(error)
                }
            }
        }
        .await;
        if let Err(error) = &result {
            let id = self.ids.next_id().map_err(|_| {
                tracing::error!(event="audit.persistence_failed", %request_id, "initial credential failure audit unavailable");
                CredentialError::Internal
            })?;
            let event = AuditEvent {
                id,
                request_id,
                tenant_id: None,
                actor_type: ActorType::System,
                actor_id: None,
                action: "credential.set".into(),
                resource_type: "credential".into(),
                resource_id: None,
                before_data: None,
                after_data: Some(
                    json!({"code": target_id.map(|id| id.to_string()), "status": "initialization_failed"}),
                ),
                result: AuditResult::Failure,
                failure_reason: Some(error.failure_reason()),
                created_at: Utc::now(),
            };
            self.audit.record_failure(&event).await.map_err(|_| {
                crate::error::internal("credential.service");
                CredentialError::Internal
            })?;
        }
        result
    }

    pub async fn set_password(
        &self,
        user_id: SnowflakeId,
        secret: SecretString,
        actor: AuditActor,
    ) -> Result<(CredentialMetadata, bool), CredentialError> {
        if let Err(issue) = validate_password(&secret) {
            let error = CredentialError::from(issue);
            self.record_failure(
                actor,
                "credential.set",
                None,
                user_id,
                "validation_failed",
                &error,
            )
            .await;
            return Err(error);
        }
        let credential_hash = match credential_tx::hash_password(secret).await {
            Ok(hash) => hash,
            Err(_) => {
                crate::error::internal("credential.service");
                let error = CredentialError::Internal;
                self.record_failure(
                    actor,
                    "credential.set",
                    None,
                    user_id,
                    "hash_failed",
                    &error,
                )
                .await;
                return Err(error);
            }
        };
        let audit_id = self.next_id()?;
        let mut tx = self.pool.begin().await.map_err(|error| {
            crate::error::sql_error("credential.begin", error);
            CredentialError::Internal
        })?;
        if let Err(error) = crate::user::tx::lock_existing(&mut tx, user_id).await {
            let _ = tx.rollback().await;
            let error = CredentialError::from_user_error(error);
            self.record_failure(actor, "credential.set", None, user_id, "not_found", &error)
                .await;
            return Err(error);
        }
        let existing = match credential_tx::find_password(&mut tx, user_id).await {
            Ok(existing) => existing,
            Err(error) => {
                let _ = tx.rollback().await;
                self.record_failure(actor, "credential.set", None, user_id, "failed", &error)
                    .await;
                return Err(error);
            }
        };
        let now = Utc::now();
        let (credential, created) = match existing {
            Some(existing) => {
                match credential_tx::rotate_password(
                    &mut tx,
                    existing.id,
                    user_id,
                    &credential_hash,
                    now,
                )
                .await
                {
                    Ok(Some(updated)) => (updated, false),
                    Ok(None) | Err(_) => {
                        let _ = tx.rollback().await;
                        crate::error::internal("credential.service");
                        let error = CredentialError::Internal;
                        self.record_failure(
                            actor,
                            "credential.set",
                            Some(existing.id),
                            user_id,
                            "failed",
                            &error,
                        )
                        .await;
                        return Err(error);
                    }
                }
            }
            None => {
                let credential_id = self.next_id()?;
                match credential_tx::insert_password(
                    &mut tx,
                    credential_id,
                    user_id,
                    &credential_hash,
                    now,
                )
                .await
                {
                    Ok(inserted) => (inserted, true),
                    Err(_) => {
                        let _ = tx.rollback().await;
                        crate::error::internal("credential.service");
                        let error = CredentialError::Internal;
                        self.record_failure(
                            actor,
                            "credential.set",
                            None,
                            user_id,
                            "failed",
                            &error,
                        )
                        .await;
                        return Err(error);
                    }
                }
            }
        };
        let metadata = credential.metadata();
        let status = if created { "created" } else { "rotated" };
        let event = self.audit_event(
            audit_id,
            actor,
            "credential.set",
            Some(metadata.id),
            user_id,
            created.then_some("present"),
            status,
            now,
        );
        if self.audit.record_success(&mut tx, &event).await.is_err() {
            let _ = tx.rollback().await;
            crate::error::internal("credential.service");
            let error = CredentialError::Internal;
            self.record_failure(
                actor,
                "credential.set",
                Some(metadata.id),
                user_id,
                "failed",
                &error,
            )
            .await;
            return Err(error);
        }
        if let Err(error) = tx.commit().await {
            crate::error::sql_error("credential.commit", error);
            crate::error::internal("credential.service");
            let error = CredentialError::Internal;
            self.record_failure(
                actor,
                "credential.set",
                Some(metadata.id),
                user_id,
                "failed",
                &error,
            )
            .await;
            return Err(error);
        }
        Ok((metadata, created))
    }

    pub async fn revoke_password(
        &self,
        user_id: SnowflakeId,
        actor: AuditActor,
    ) -> Result<(), CredentialError> {
        let audit_id = self.next_id()?;
        let mut tx = self.pool.begin().await.map_err(|error| {
            crate::error::sql_error("credential.begin", error);
            CredentialError::Internal
        })?;
        if let Err(error) = crate::user::tx::lock_existing(&mut tx, user_id).await {
            let _ = tx.rollback().await;
            let error = CredentialError::from_user_error(error);
            self.record_failure(
                actor,
                "credential.revoke",
                None,
                user_id,
                "not_found",
                &error,
            )
            .await;
            return Err(error);
        }
        let credential = match credential_tx::find_password(&mut tx, user_id).await {
            Ok(Some(credential)) => credential,
            Ok(None) => {
                let _ = tx.rollback().await;
                let error = CredentialError::NotFound;
                self.record_failure(
                    actor,
                    "credential.revoke",
                    None,
                    user_id,
                    "not_found",
                    &error,
                )
                .await;
                return Err(error);
            }
            Err(_) => {
                let _ = tx.rollback().await;
                crate::error::internal("credential.service");
                let error = CredentialError::Internal;
                self.record_failure(actor, "credential.revoke", None, user_id, "failed", &error)
                    .await;
                return Err(error);
            }
        };
        match credential_tx::delete_password(&mut tx, credential.id, user_id).await {
            Ok(true) => {}
            Ok(false) | Err(_) => {
                let _ = tx.rollback().await;
                crate::error::internal("credential.service");
                let error = CredentialError::Internal;
                self.record_failure(
                    actor,
                    "credential.revoke",
                    Some(credential.id),
                    user_id,
                    "failed",
                    &error,
                )
                .await;
                return Err(error);
            }
        }
        let now = Utc::now();
        let event = self.audit_event(
            audit_id,
            actor,
            "credential.revoke",
            Some(credential.id),
            user_id,
            Some("present"),
            "revoked",
            now,
        );
        if self.audit.record_success(&mut tx, &event).await.is_err() {
            let _ = tx.rollback().await;
            crate::error::internal("credential.service");
            let error = CredentialError::Internal;
            self.record_failure(
                actor,
                "credential.revoke",
                Some(credential.id),
                user_id,
                "failed",
                &error,
            )
            .await;
            return Err(error);
        }
        if let Err(error) = tx.commit().await {
            crate::error::sql_error("credential.commit", error);
            crate::error::internal("credential.service");
            let error = CredentialError::Internal;
            self.record_failure(
                actor,
                "credential.revoke",
                Some(credential.id),
                user_id,
                "failed",
                &error,
            )
            .await;
            return Err(error);
        }
        Ok(())
    }

    fn next_id(&self) -> Result<SnowflakeId, CredentialError> {
        self.ids.next_id().map_err(|_| {
            crate::error::internal("credential.service");
            CredentialError::Internal
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn audit_event(
        &self,
        id: SnowflakeId,
        actor: AuditActor,
        action: &'static str,
        resource_id: Option<SnowflakeId>,
        user_id: SnowflakeId,
        before_status: Option<&'static str>,
        after_status: &'static str,
        now: DateTime<Utc>,
    ) -> AuditEvent {
        let code = user_id.to_string();
        AuditEvent {
            id,
            request_id: actor.request_id,
            tenant_id: None,
            actor_type: ActorType::Platform,
            actor_id: Some(actor.actor_id),
            action: action.into(),
            resource_type: "credential".into(),
            resource_id,
            before_data: before_status.map(|status| json!({"code": &code, "status": status})),
            after_data: Some(json!({"code": &code, "status": after_status})),
            result: AuditResult::Success,
            failure_reason: None,
            created_at: now,
        }
    }

    #[allow(clippy::too_many_arguments)]
    async fn record_failure(
        &self,
        actor: AuditActor,
        action: &'static str,
        resource_id: Option<SnowflakeId>,
        user_id: SnowflakeId,
        status: &'static str,
        error: &CredentialError,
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
            resource_type: "credential".into(),
            resource_id,
            before_data: None,
            after_data: Some(json!({"code": user_id.to_string(), "status": status})),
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
    use crate::{AuditService, CredentialService, NewUser, UserService};
    use iam_http::{RequestId, SnowflakeGenerator};

    fn actor(ids: &SnowflakeGenerator) -> AuditActor {
        AuditActor {
            request_id: RequestId::now_v7(),
            actor_id: ids.next_id().unwrap(),
        }
    }

    #[sqlx::test(migrator = "iam_database::MIGRATOR")]
    async fn login_verification_uses_real_or_dummy_hash(pool: PgPool) {
        let ids = Arc::new(SnowflakeGenerator::new(62).unwrap());
        let audit = AuditService::new(pool.clone());
        let users = UserService::new(pool.clone(), ids.clone(), audit.clone());
        let verifier = CredentialService::new(pool.clone());
        let commands = CredentialUseCases::new(pool.clone(), ids.clone(), audit);
        let password = "login-verifier-password";
        let user = users
            .create(
                NewUser {
                    username: "login.verifier".into(),
                    email: "login.verifier@example.com".into(),
                    display_name: None,
                },
                actor(&ids),
            )
            .await
            .unwrap();

        assert!(
            !verifier
                .verify_login_password(Some(user.id), SecretString::from(password.to_owned()),)
                .await
                .unwrap()
        );
        commands
            .set_password(
                user.id,
                SecretString::from(password.to_owned()),
                actor(&ids),
            )
            .await
            .unwrap();
        assert!(
            verifier
                .verify_login_password(Some(user.id), SecretString::from(password.to_owned()),)
                .await
                .unwrap()
        );
        assert!(
            !verifier
                .verify_login_password(
                    Some(user.id),
                    SecretString::from("wrong-login-password".to_owned()),
                )
                .await
                .unwrap()
        );
        assert!(
            !verifier
                .verify_login_password(None, SecretString::from(password.to_owned()),)
                .await
                .unwrap()
        );
    }
}
