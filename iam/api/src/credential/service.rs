use super::{
    domain::{CredentialMetadata, CredentialType},
    error::CredentialError,
    repository,
};
use crate::{ActorType, AuditActor, AuditEvent, AuditResult, AuditService, UserService};
use chrono::{DateTime, Utc};
use iam_core::{SnowflakeGenerator, SnowflakeId};
use iam_database::PgPool;
use secrecy::SecretString;
use serde_json::json;
use std::sync::Arc;

#[derive(Clone)]
pub struct CredentialService {
    pool: PgPool,
    ids: Arc<SnowflakeGenerator>,
    audit: AuditService,
    users: UserService,
}

impl CredentialService {
    pub fn new(
        pool: PgPool,
        ids: Arc<SnowflakeGenerator>,
        audit: AuditService,
        users: UserService,
    ) -> Self {
        Self {
            pool,
            ids,
            audit,
            users,
        }
    }

    pub async fn get_password_metadata(
        &self,
        user_id: SnowflakeId,
    ) -> Result<CredentialMetadata, CredentialError> {
        let mut connection = self
            .pool
            .acquire()
            .await
            .map_err(|_| CredentialError::Internal)?;
        repository::find_by_user_and_type(&mut connection, user_id, CredentialType::Password)
            .await?
            .map(|credential| credential.metadata())
            .ok_or(CredentialError::NotFound)
    }

    pub async fn set_password(
        &self,
        user_id: SnowflakeId,
        secret: SecretString,
        actor: AuditActor,
    ) -> Result<(CredentialMetadata, bool), CredentialError> {
        if let Err(issue) = super::domain::validate_password(&secret) {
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
        let credential_hash = match repository::hash_password(secret).await {
            Ok(hash) => hash,
            Err(_) => {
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
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|_| CredentialError::Internal)?;
        if let Err(error) = self.users.lock_existing(&mut tx, user_id).await {
            let _ = tx.rollback().await;
            let error = CredentialError::from_user_error(error);
            self.record_failure(actor, "credential.set", None, user_id, "not_found", &error)
                .await;
            return Err(error);
        }
        let existing =
            match repository::find_by_user_and_type(&mut tx, user_id, CredentialType::Password)
                .await
            {
                Ok(existing) => existing,
                Err(error) => {
                    let _ = tx.rollback().await;
                    let error = CredentialError::from(error);
                    self.record_failure(actor, "credential.set", None, user_id, "failed", &error)
                        .await;
                    return Err(error);
                }
            };
        let now = Utc::now();
        let (credential, created) = match existing {
            Some(existing) => {
                match repository::update_hash(
                    &mut tx,
                    existing.id,
                    user_id,
                    CredentialType::Password,
                    &credential_hash,
                    now,
                )
                .await
                {
                    Ok(Some(updated)) => (updated, false),
                    Ok(None) | Err(_) => {
                        let _ = tx.rollback().await;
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
                match repository::insert(
                    &mut tx,
                    credential_id,
                    user_id,
                    CredentialType::Password,
                    &credential_hash,
                    now,
                )
                .await
                {
                    Ok(inserted) => (inserted, true),
                    Err(_) => {
                        let _ = tx.rollback().await;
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
        if tx.commit().await.is_err() {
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
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|_| CredentialError::Internal)?;
        if let Err(error) = self.users.lock_existing(&mut tx, user_id).await {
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
        let credential =
            match repository::find_by_user_and_type(&mut tx, user_id, CredentialType::Password)
                .await
            {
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
                    let error = CredentialError::Internal;
                    self.record_failure(
                        actor,
                        "credential.revoke",
                        None,
                        user_id,
                        "failed",
                        &error,
                    )
                    .await;
                    return Err(error);
                }
            };
        match repository::delete(&mut tx, credential.id, user_id, CredentialType::Password).await {
            Ok(true) => {}
            Ok(false) | Err(_) => {
                let _ = tx.rollback().await;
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
        if tx.commit().await.is_err() {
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

    pub async fn verify_password(
        &self,
        user_id: SnowflakeId,
        secret: SecretString,
    ) -> Result<Option<bool>, CredentialError> {
        super::domain::validate_password(&secret)?;
        let mut connection = self
            .pool
            .acquire()
            .await
            .map_err(|_| CredentialError::Internal)?;
        let Some(credential) =
            repository::find_by_user_and_type(&mut connection, user_id, CredentialType::Password)
                .await?
        else {
            return Ok(None);
        };
        repository::verify_password(credential.credential_hash, secret)
            .await
            .map(Some)
            .map_err(Into::into)
    }

    fn next_id(&self) -> Result<SnowflakeId, CredentialError> {
        self.ids.next_id().map_err(|_| CredentialError::Internal)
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
