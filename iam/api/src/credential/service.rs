use super::{
    domain::{CredentialMetadata, CredentialType},
    error::CredentialError,
    repository,
};
use crate::{ActorType, AuditActor, AuditEvent, AuditResult, AuditService, UserService};
use chrono::{DateTime, Utc};
use iam_database::PgPool;
use iam_http::{RequestId, SnowflakeGenerator, SnowflakeId};
use secrecy::SecretString;
use serde_json::json;
use std::sync::Arc;

const LOGIN_DUMMY_PASSWORD_HASH: &str = "$argon2id$v=19$m=19456,t=2,p=1$ZHVtbXktYXV0aC1zYWx0LTE2$F3jRrLeYGtu9l/Fu47Z7NtCb647xyycte8QErSbymjo";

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
        let mut connection = self.pool.acquire().await.map_err(|error| {
            crate::error::sql_error("credential.acquire", error);
            CredentialError::Internal
        })?;
        repository::find_by_user_and_type(&mut connection, user_id, CredentialType::Password)
            .await?
            .map(|credential| credential.metadata())
            .ok_or(CredentialError::NotFound)
    }

    /// Trusted local seed only. Creates a missing credential; never rotates or
    /// restores a user or any role assignment. Directory synchronization is a
    /// separate, already committed phase of the caller's seed operation.
    pub async fn initialize_initial_admin_password(
        &self,
        secret: SecretString,
    ) -> Result<(CredentialMetadata, bool), CredentialError> {
        let request_id = RequestId::now_v7();
        let mut target_id = None;
        let result = async {
            super::domain::validate_password(&secret)?;
            let user = self
                .users
                .find_by_normalized_username("platform.admin")
                .await
                .map_err(CredentialError::from_user_error)?
                .ok_or(CredentialError::NotFound)?;
            target_id = Some(user.id);
            let credential_hash = repository::hash_password(secret).await?;
            let mut tx = self.pool.begin().await.map_err(|error| {
                crate::error::sql_error("credential.begin", error);
                CredentialError::Internal
            })?;
            let outcome = async {
                let locked = self
                    .users
                    .lock_existing(&mut tx, user.id)
                    .await
                    .map_err(CredentialError::from_user_error)?;
                if locked.username != "platform.admin" || locked.status != crate::UserStatus::Active
                {
                    return Err(CredentialError::NotFound);
                }
                if let Some(existing) =
                    repository::find_by_user_and_type(&mut tx, user.id, CredentialType::Password)
                        .await?
                {
                    return Ok((existing.metadata(), false));
                }
                let now = Utc::now();
                let credential = repository::insert(
                    &mut tx,
                    self.next_id()?,
                    user.id,
                    CredentialType::Password,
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
                    crate::error::internal("credential.service");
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

    pub async fn verify_password(
        &self,
        user_id: SnowflakeId,
        secret: SecretString,
    ) -> Result<Option<bool>, CredentialError> {
        super::domain::validate_password(&secret)?;
        let mut connection = self.pool.acquire().await.map_err(|error| {
            crate::error::sql_error("credential.acquire", error);
            CredentialError::Internal
        })?;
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

    pub(crate) async fn verify_login_password(
        &self,
        eligible_user_id: Option<SnowflakeId>,
        secret: SecretString,
    ) -> Result<bool, CredentialError> {
        let credential_hash = if let Some(user_id) = eligible_user_id {
            let mut connection = self.pool.acquire().await.map_err(|error| {
                crate::error::sql_error("credential.acquire", error);
                CredentialError::Internal
            })?;
            repository::find_by_user_and_type(&mut connection, user_id, CredentialType::Password)
                .await?
                .map(|credential| credential.credential_hash)
        } else {
            None
        };
        let has_credential = credential_hash.is_some();
        let verifier = credential_hash.unwrap_or_else(|| LOGIN_DUMMY_PASSWORD_HASH.to_owned());
        let matched = repository::verify_password(verifier, secret).await?;
        Ok(has_credential && matched)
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
    use crate::{NewUser, UserService};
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
        let credentials = CredentialService::new(pool.clone(), ids.clone(), audit, users.clone());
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
            !credentials
                .verify_login_password(Some(user.id), SecretString::from(password.to_owned()),)
                .await
                .unwrap()
        );
        credentials
            .set_password(
                user.id,
                SecretString::from(password.to_owned()),
                actor(&ids),
            )
            .await
            .unwrap();
        assert!(
            credentials
                .verify_login_password(Some(user.id), SecretString::from(password.to_owned()),)
                .await
                .unwrap()
        );
        assert!(
            !credentials
                .verify_login_password(
                    Some(user.id),
                    SecretString::from("wrong-login-password".to_owned()),
                )
                .await
                .unwrap()
        );
        assert!(
            !credentials
                .verify_login_password(None, SecretString::from(password.to_owned()),)
                .await
                .unwrap()
        );
    }
}
