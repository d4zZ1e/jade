use crate::auth::{
    domain::{LoginSession, Workspace, WorkspaceContext, WorkspaceScope, WorkspaceUser},
    error::{AuthError, TokenError},
    limiter::LoginLimiter,
    token::JwtCodec,
};
use crate::{CredentialError, CredentialService, User, UserError, UserStatus};
use iam_database::{PgConnection, PgPool};
use iam_http::SnowflakeId;
use secrecy::{ExposeSecret, SecretString};
use std::{
    collections::hash_map::DefaultHasher,
    hash::{Hash, Hasher},
    net::IpAddr,
};

const PLATFORM_WORKSPACE_ID: &str = "platform";
const PLATFORM_WORKSPACE_NAME: &str = "平台管理中心";

fn tenant_workspace_id(tenant_id: SnowflakeId) -> String {
    format!("tenant:{tenant_id}")
}

#[derive(Clone)]
pub(crate) struct AuthService {
    codec: JwtCodec,
    limiter: LoginLimiter,
    pool: PgPool,
    credentials: CredentialService,
}

impl AuthService {
    pub(crate) fn new(
        jwt_secret: SecretString,
        limiter_capacity: usize,
        pool: PgPool,
        credentials: CredentialService,
    ) -> Self {
        Self {
            codec: JwtCodec::new(&jwt_secret),
            limiter: LoginLimiter::new(limiter_capacity),
            pool,
            credentials,
        }
    }

    pub(crate) async fn login(
        &self,
        raw_username: String,
        secret: SecretString,
        client_ip: IpAddr,
    ) -> Result<LoginSession, AuthError> {
        let normalized = crate::user::tx::normalize_authentication_username(&raw_username);
        let limiter_key = match &normalized {
            Ok(username) => username.clone(),
            Err(_) => invalid_username_key(&raw_username),
        };
        if let Err(retry_after_secs) = self.limiter.check(&limiter_key, client_ip) {
            tracing::warn!(
                event = "authentication.login_rate_limited",
                retry_after_secs,
                "login rate limit exceeded"
            );
            return Err(AuthError::RateLimited { retry_after_secs });
        }

        let eligible_user = match normalized {
            Ok(username) => {
                let lookup = match self.pool.acquire().await {
                    Ok(mut connection) => {
                        crate::user::tx::find_by_normalized_username(&mut connection, &username)
                            .await
                    }
                    Err(_) => Err(UserError::Internal),
                };
                match lookup {
                    Ok(Some(user)) if user.status == UserStatus::Active => Some(user),
                    Ok(Some(_) | None) => None,
                    Err(_) => {
                        tracing::error!(
                            event = "authentication.user_lookup_failed",
                            "login user lookup failed"
                        );
                        return Err(AuthError::Unavailable);
                    }
                }
            }
            Err(_) => None,
        };
        let eligible_user_id = eligible_user.as_ref().map(|user| user.id);

        let verified = match self
            .credentials
            .verify_login_password(eligible_user_id, secret)
            .await
        {
            Ok(verified) => verified,
            Err(
                CredentialError::Unauthenticated
                | CredentialError::NotFound
                | CredentialError::Validation(_)
                | CredentialError::Internal,
            ) => {
                tracing::error!(
                    event = "authentication.credential_verification_failed",
                    "login credential verification failed"
                );
                return Err(AuthError::Unavailable);
            }
        };

        let Some(user) = eligible_user.filter(|_| verified) else {
            tracing::warn!(
                event = "authentication.login_failed",
                reason = "invalid_credentials",
                "login rejected"
            );
            return Err(AuthError::InvalidCredentials);
        };
        let mut connection = self.pool.acquire().await.map_err(|_| {
            tracing::error!(
                event = "authentication.context_lookup_failed",
                "authentication context connection failed"
            );
            AuthError::Unavailable
        })?;
        let context = self
            .load_workspace_context(&mut connection, &user, None)
            .await?;
        let permissions = load_platform_permissions(&mut connection, user.id).await?;
        let session = self.issue_session(user.id, None, context, permissions)?;
        tracing::info!(
            event = "authentication.login_succeeded",
            user_id = %user.id,
            "login succeeded"
        );
        Ok(session)
    }

    pub(crate) async fn switch_tenant(
        &self,
        user_id: SnowflakeId,
        tenant_id: SnowflakeId,
    ) -> Result<LoginSession, AuthError> {
        let mut connection = self.pool.acquire().await.map_err(|_| {
            tracing::error!(
                event = "authentication.switch_tenant_lookup_failed",
                "tenant switch connection failed"
            );
            AuthError::Unavailable
        })?;
        let user = match crate::user::tx::find_by_id(&mut connection, user_id).await {
            Ok(Some(user)) if user.status == UserStatus::Active => user,
            Ok(Some(_) | None) | Err(UserError::NotFound) => {
                tracing::warn!(
                    event = "authentication.switch_tenant_failed",
                    reason = "tenant_access_denied",
                    "tenant switch rejected"
                );
                return Err(AuthError::TenantAccessDenied);
            }
            Err(_) => {
                tracing::error!(
                    event = "authentication.switch_tenant_lookup_failed",
                    "tenant switch user lookup failed"
                );
                return Err(AuthError::Unavailable);
            }
        };
        let membership = match crate::member::tx::resolve_active_membership(
            &mut connection,
            tenant_id,
            user.id,
            false,
        )
        .await
        {
            Ok(membership) => membership,
            Err(_) => {
                tracing::error!(
                    event = "authentication.switch_tenant_lookup_failed",
                    "tenant switch membership lookup failed"
                );
                return Err(AuthError::Unavailable);
            }
        };
        let Some(member_id) = membership else {
            tracing::warn!(
                event = "authentication.switch_tenant_failed",
                reason = "tenant_access_denied",
                "tenant switch rejected"
            );
            return Err(AuthError::TenantAccessDenied);
        };
        let context = self
            .load_workspace_context(&mut connection, &user, Some(tenant_id))
            .await?;
        let selected_workspace_id = tenant_workspace_id(tenant_id);
        if context.default_workspace_id.as_deref() != Some(selected_workspace_id.as_str()) {
            tracing::warn!(
                event = "authentication.switch_tenant_failed",
                reason = "tenant_access_denied",
                "tenant switch rejected"
            );
            return Err(AuthError::TenantAccessDenied);
        }
        let permissions = load_tenant_permissions(&mut connection, tenant_id, member_id).await?;
        let session = self.issue_session(user.id, Some(tenant_id), context, permissions)?;
        tracing::info!(
            event = "authentication.tenant_switched",
            user_id = %user.id,
            "tenant switched"
        );
        Ok(session)
    }

    async fn load_workspace_context(
        &self,
        connection: &mut PgConnection,
        user: &User,
        current_tenant_id: Option<SnowflakeId>,
    ) -> Result<WorkspaceContext, AuthError> {
        let rows: Vec<(i64, String)> = sqlx::query_as(
            r#"SELECT t.id, t.name
               FROM tenant_members tm
               JOIN tenants t ON t.id = tm.tenant_id
               WHERE tm.user_id = $1
                 AND tm.status = 'active'
                 AND t.status = 'active'
               ORDER BY t.id"#,
        )
        .bind(user.id.get())
        .fetch_all(&mut *connection)
        .await
        .map_err(|error| {
            crate::error::sql_error("authentication.context.tenants", error);
            tracing::error!(
                event = "authentication.context_lookup_failed",
                "authentication context tenant lookup failed"
            );
            AuthError::Unavailable
        })?;
        let tenant_workspaces = rows
            .into_iter()
            .map(|(id, name)| {
                let id = SnowflakeId::try_from(id).map_err(|_| {
                    crate::error::internal("authentication.context.tenants");
                    AuthError::Unavailable
                })?;
                Ok(Workspace {
                    id: tenant_workspace_id(id),
                    scope: WorkspaceScope::Tenant,
                    tenant_id: Some(id),
                    name,
                })
            })
            .collect::<Result<Vec<_>, AuthError>>()?;
        let is_platform_admin = {
            use crate::role::domain::repository::RoleRepository;
            connection
                .has_active_platform_role(user.id)
                .await
                .map_err(|_| {
                    tracing::error!(
                        event = "authentication.platform_role_lookup_failed",
                        "authentication context platform role lookup failed"
                    );
                    AuthError::Unavailable
                })?
        };
        let mut workspaces =
            Vec::with_capacity(tenant_workspaces.len() + usize::from(is_platform_admin));
        if is_platform_admin {
            workspaces.push(Workspace {
                id: PLATFORM_WORKSPACE_ID.to_owned(),
                scope: WorkspaceScope::Platform,
                tenant_id: None,
                name: PLATFORM_WORKSPACE_NAME.to_owned(),
            });
        }
        workspaces.extend(tenant_workspaces);
        let default_workspace_id = current_tenant_id
            .and_then(|tenant_id| {
                let selected = tenant_workspace_id(tenant_id);
                workspaces
                    .iter()
                    .find(|workspace| workspace.id == selected)
                    .map(|workspace| workspace.id.clone())
            })
            .or_else(|| {
                workspaces
                    .iter()
                    .find(|workspace| workspace.scope == WorkspaceScope::Tenant)
                    .map(|workspace| workspace.id.clone())
            })
            .or_else(|| workspaces.first().map(|workspace| workspace.id.clone()));
        Ok(WorkspaceContext {
            user: WorkspaceUser {
                id: user.id,
                name: user
                    .display_name
                    .clone()
                    .unwrap_or_else(|| user.username.clone()),
            },
            workspaces,
            default_workspace_id,
        })
    }

    fn issue_session(
        &self,
        user_id: SnowflakeId,
        tenant_id: Option<SnowflakeId>,
        context: WorkspaceContext,
        permissions: Vec<String>,
    ) -> Result<LoginSession, AuthError> {
        match self.codec.issue_pair(user_id, tenant_id) {
            Ok(tokens) => Ok(LoginSession {
                tokens,
                context,
                permissions,
            }),
            Err(TokenError::Signing | TokenError::Invalid) => {
                crate::error::internal("authentication.token_issue");
                tracing::error!(
                    event = "authentication.token_issue_failed",
                    "authentication token issuance failed"
                );
                Err(AuthError::Internal)
            }
        }
    }

    pub(crate) async fn refresh(
        &self,
        refresh_token: SecretString,
    ) -> Result<SecretString, AuthError> {
        let (user_id, tenant_id) = match self.codec.verify_refresh(refresh_token.expose_secret()) {
            Ok(identity) => identity,
            Err(TokenError::Signing | TokenError::Invalid) => {
                tracing::warn!(
                    event = "authentication.refresh_failed",
                    reason = "invalid_token",
                    "refresh rejected"
                );
                return Err(AuthError::InvalidRefreshToken);
            }
        };
        let lookup = match self.pool.acquire().await {
            Ok(mut connection) => crate::user::tx::find_by_id(&mut connection, user_id).await,
            Err(_) => Err(UserError::Internal),
        };
        let user = match lookup {
            Ok(Some(user)) => user,
            Ok(None) | Err(UserError::NotFound) => {
                tracing::warn!(
                    event = "authentication.refresh_failed",
                    reason = "invalid_token",
                    "refresh rejected"
                );
                return Err(AuthError::InvalidRefreshToken);
            }
            Err(_) => {
                tracing::error!(
                    event = "authentication.user_lookup_failed",
                    "refresh user lookup failed"
                );
                return Err(AuthError::Unavailable);
            }
        };
        if user.status != UserStatus::Active {
            tracing::warn!(
                event = "authentication.refresh_failed",
                reason = "invalid_token",
                "refresh rejected"
            );
            return Err(AuthError::InvalidRefreshToken);
        }
        match self.codec.issue_access(user.id, tenant_id) {
            Ok(token) => {
                tracing::info!(
                    event = "authentication.refresh_succeeded",
                    user_id = %user.id,
                    "refresh succeeded"
                );
                Ok(token)
            }
            Err(TokenError::Signing | TokenError::Invalid) => {
                crate::error::internal("authentication.refresh.token_issue");
                tracing::error!(
                    event = "authentication.token_issue_failed",
                    "refresh token issuance failed"
                );
                Err(AuthError::Internal)
            }
        }
    }

    pub(crate) fn verify_access_token(
        &self,
        token: &str,
    ) -> Result<(SnowflakeId, Option<SnowflakeId>), TokenError> {
        self.codec.verify_access(token)
    }
}

async fn load_platform_permissions(
    connection: &mut PgConnection,
    user_id: SnowflakeId,
) -> Result<Vec<String>, AuthError> {
    crate::permission::platform_permission_codes(connection, user_id)
        .await
        .map_err(|error| {
            crate::error::sql_error("authentication.permissions.platform", error);
            tracing::error!(
                event = "authentication.permission_lookup_failed",
                "authentication platform permission lookup failed"
            );
            AuthError::Unavailable
        })
}

async fn load_tenant_permissions(
    connection: &mut PgConnection,
    tenant_id: SnowflakeId,
    member_id: SnowflakeId,
) -> Result<Vec<String>, AuthError> {
    crate::permission::tenant_permission_codes(connection, tenant_id, member_id)
        .await
        .map_err(|error| {
            crate::error::sql_error("authentication.permissions.tenant", error);
            tracing::error!(
                event = "authentication.permission_lookup_failed",
                "authentication tenant permission lookup failed"
            );
            AuthError::Unavailable
        })
}

fn invalid_username_key(raw_username: &str) -> String {
    let mut hasher = DefaultHasher::new();
    raw_username.hash(&mut hasher);
    format!("invalid:{:016x}", hasher.finish())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        AuditActor, AuditService, NewMember, NewTenant, NewUser, TenantService, User, UserChanges,
        UserService,
    };
    use chrono::Utc;
    use iam_database::PgPool;
    use iam_http::{RequestId, SnowflakeGenerator};
    use jsonwebtoken::{Algorithm, EncodingKey, Header, encode};
    use std::{
        io,
        net::Ipv4Addr,
        sync::{Arc, Mutex},
    };
    use tracing_subscriber::fmt::MakeWriter;

    const TEST_SECRET: &str = "test-only-jwt-secret-d3c7ad8d5eef4c27b287f4a3820a8b48";
    const TEST_PASSWORD: &str = "login-integration-password";

    fn actor(ids: &SnowflakeGenerator) -> AuditActor {
        AuditActor {
            request_id: RequestId::now_v7(),
            actor_id: ids.next_id().unwrap(),
        }
    }

    fn ip() -> IpAddr {
        IpAddr::V4(Ipv4Addr::new(192, 0, 2, 10))
    }

    #[derive(Clone)]
    struct Capture(Arc<Mutex<Vec<u8>>>);

    impl<'a> MakeWriter<'a> for Capture {
        type Writer = Capture;

        fn make_writer(&'a self) -> Self::Writer {
            self.clone()
        }
    }

    impl io::Write for Capture {
        fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(buffer);
            Ok(buffer.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    struct Fixture {
        auth: AuthService,
        users: UserService,
        credential_commands: crate::CredentialUseCases,
        member_commands: crate::MemberUseCases,
        tenants: TenantService,
        ids: Arc<SnowflakeGenerator>,
        pool: PgPool,
    }

    impl Fixture {
        fn new(pool: PgPool) -> Self {
            let ids = Arc::new(SnowflakeGenerator::new(63).unwrap());
            let audit = AuditService::new(pool.clone());
            let users = UserService::new(pool.clone(), ids.clone(), audit.clone());
            let credentials = CredentialService::new(pool.clone());
            let credential_commands =
                crate::CredentialUseCases::new(pool.clone(), ids.clone(), audit);
            let tenants =
                TenantService::new(pool.clone(), ids.clone(), AuditService::new(pool.clone()));
            let member_commands = crate::MemberUseCases::new(
                pool.clone(),
                ids.clone(),
                AuditService::new(pool.clone()),
            );
            let auth = AuthService::new(
                SecretString::from(TEST_SECRET.to_owned()),
                100,
                pool.clone(),
                credentials,
            );
            Self {
                auth,
                users,
                credential_commands,
                member_commands,
                tenants,
                ids,
                pool,
            }
        }

        async fn user(&self, username: &str) -> User {
            self.users
                .create(
                    NewUser {
                        username: username.into(),
                        email: format!("{username}@example.com"),
                        display_name: None,
                    },
                    actor(&self.ids),
                )
                .await
                .unwrap()
        }

        async fn set_password(&self, user: &User) {
            self.credential_commands
                .set_password(
                    user.id,
                    SecretString::from(TEST_PASSWORD.to_owned()),
                    actor(&self.ids),
                )
                .await
                .unwrap();
        }

        async fn tenant(&self, code: &str) -> crate::Tenant {
            self.tenants
                .create(
                    NewTenant {
                        code: code.into(),
                        name: code.into(),
                    },
                    actor(&self.ids),
                )
                .await
                .unwrap()
        }

        async fn add_member(&self, tenant_id: SnowflakeId, user_id: SnowflakeId) -> crate::Member {
            self.member_commands
                .add_trusted(tenant_id, NewMember { user_id }, actor(&self.ids))
                .await
                .unwrap()
        }

        fn codec(&self) -> JwtCodec {
            JwtCodec::new(&SecretString::from(TEST_SECRET.to_owned()))
        }
    }

    fn password(value: &str) -> SecretString {
        SecretString::from(value.to_owned())
    }

    #[sqlx::test(migrator = "iam_database::MIGRATOR")]
    async fn login_normalizes_and_returns_same_error_for_all_invalid_states(pool: PgPool) {
        let capture = Capture(Arc::new(Mutex::new(Vec::new())));
        let subscriber = tracing_subscriber::fmt()
            .with_env_filter("trace")
            .with_ansi(false)
            .with_writer(capture.clone())
            .finish();
        let _guard = tracing::subscriber::set_default(subscriber);
        let fixture = Fixture::new(pool);
        let active = fixture.user("alice.login").await;
        fixture.set_password(&active).await;
        fixture.user("no.credential").await;
        let disabled = fixture.user("disabled.login").await;
        fixture.set_password(&disabled).await;
        fixture
            .users
            .update(
                disabled.id,
                UserChanges {
                    status: Some(UserStatus::Disabled),
                    ..Default::default()
                },
                actor(&fixture.ids),
            )
            .await
            .unwrap();

        let session = fixture
            .auth
            .login("  ALICE.LOGIN ".into(), password(TEST_PASSWORD), ip())
            .await
            .unwrap();
        let pair = &session.tokens;
        assert_eq!(
            fixture
                .auth
                .verify_access_token(pair.access_secret().expose_secret())
                .unwrap(),
            (active.id, None)
        );
        assert_eq!(session.context.user.id, active.id);
        assert_eq!(session.context.user.name, "alice.login");
        assert!(session.context.workspaces.is_empty());
        assert_eq!(session.context.default_workspace_id, None);
        let issued_access = pair.access_secret().expose_secret().to_owned();
        let issued_refresh = pair.refresh_secret().expose_secret().to_owned();

        let invalid = [
            ("missing.account", password(TEST_PASSWORD)),
            ("no.credential", password(TEST_PASSWORD)),
            ("alice.login", password("wrong-login-password")),
            ("disabled.login", password(TEST_PASSWORD)),
            ("alice.login@example.com", password(TEST_PASSWORD)),
        ];
        for (username, secret) in invalid {
            let error = fixture
                .auth
                .login(username.into(), secret, ip())
                .await
                .err()
                .unwrap();
            assert!(matches!(error, AuthError::InvalidCredentials));
        }
        let logged = String::from_utf8(capture.0.lock().unwrap().clone()).unwrap();
        assert!(!logged.contains(TEST_PASSWORD));
        assert!(!logged.contains(&issued_access));
        assert!(!logged.contains(&issued_refresh));
    }

    #[sqlx::test(migrator = "iam_database::MIGRATOR")]
    async fn refresh_is_reusable_only_as_refresh_and_checks_active_user(pool: PgPool) {
        let fixture = Fixture::new(pool);
        let user = fixture.user("refresh.login").await;
        fixture.set_password(&user).await;
        let session = fixture
            .auth
            .login(user.username.clone(), password(TEST_PASSWORD), ip())
            .await
            .unwrap();
        let pair = &session.tokens;
        let rows_before = table_counts(&fixture.pool).await;
        let refresh = pair.refresh_secret();
        let first = fixture.auth.refresh(refresh.clone()).await.unwrap();
        let second = fixture.auth.refresh(refresh.clone()).await.unwrap();
        assert_eq!(
            fixture
                .auth
                .verify_access_token(first.expose_secret())
                .unwrap(),
            (user.id, None)
        );
        assert_eq!(
            fixture
                .auth
                .verify_access_token(second.expose_secret())
                .unwrap(),
            (user.id, None)
        );
        assert!(matches!(
            fixture.auth.refresh(pair.access_secret().clone()).await,
            Err(AuthError::InvalidRefreshToken)
        ));
        assert_eq!(table_counts(&fixture.pool).await, rows_before);

        let tampered = tampered(refresh.expose_secret());
        assert!(matches!(
            fixture.auth.refresh(password(&tampered)).await,
            Err(AuthError::InvalidRefreshToken)
        ));
        let expired = encode_refresh(user.id, 1, "expired-refresh");
        assert!(matches!(
            fixture.auth.refresh(password(&expired)).await,
            Err(AuthError::InvalidRefreshToken)
        ));
        let missing = encode_refresh(
            fixture.ids.next_id().unwrap(),
            u64::try_from(Utc::now().timestamp()).unwrap(),
            "missing-user-refresh",
        );
        assert!(matches!(
            fixture.auth.refresh(password(&missing)).await,
            Err(AuthError::InvalidRefreshToken)
        ));

        fixture
            .users
            .update(
                user.id,
                UserChanges {
                    status: Some(UserStatus::Disabled),
                    ..Default::default()
                },
                actor(&fixture.ids),
            )
            .await
            .unwrap();
        assert!(matches!(
            fixture.auth.refresh(refresh.clone()).await,
            Err(AuthError::InvalidRefreshToken)
        ));
        assert_eq!(
            fixture
                .auth
                .verify_access_token(pair.access_secret().expose_secret())
                .unwrap(),
            (user.id, None)
        );
    }

    #[sqlx::test(migrator = "iam_database::MIGRATOR")]
    async fn login_limits_account_before_database_and_hashing(pool: PgPool) {
        let fixture = Fixture::new(pool);
        for _ in 0..10 {
            assert!(matches!(
                fixture
                    .auth
                    .login("nonexistent.limit".into(), password(TEST_PASSWORD), ip(),)
                    .await,
                Err(AuthError::InvalidCredentials)
            ));
        }
        let limited = fixture
            .auth
            .login("nonexistent.limit".into(), password(TEST_PASSWORD), ip())
            .await
            .err()
            .unwrap();
        let retry_after_secs = match limited {
            AuthError::RateLimited { retry_after_secs } => retry_after_secs,
            _ => panic!("expected login rate limit"),
        };
        assert!((1..=60).contains(&retry_after_secs));
    }

    fn tampered(token: &str) -> String {
        let signature_start = token.rfind('.').unwrap() + 1;
        let mut bytes = token.as_bytes().to_vec();
        bytes[signature_start] = if bytes[signature_start] == b'A' {
            b'B'
        } else {
            b'A'
        };
        String::from_utf8(bytes).unwrap()
    }

    fn encode_refresh(user_id: SnowflakeId, iat: u64, jti: &str) -> String {
        let kind = crate::auth::domain::TokenKind::Refresh;
        let claims = crate::auth::domain::TokenClaims::new(user_id, None, kind, iat, jti.into());
        encode(
            &Header::new(Algorithm::HS256),
            &claims,
            &EncodingKey::from_secret(TEST_SECRET.as_bytes()),
        )
        .unwrap()
    }

    async fn table_counts(pool: &PgPool) -> (i64, i64, i64) {
        (
            sqlx::query_scalar("SELECT count(*)::BIGINT FROM users")
                .fetch_one(pool)
                .await
                .unwrap(),
            sqlx::query_scalar("SELECT count(*)::BIGINT FROM user_credentials")
                .fetch_one(pool)
                .await
                .unwrap(),
            sqlx::query_scalar("SELECT count(*)::BIGINT FROM audit_events")
                .fetch_one(pool)
                .await
                .unwrap(),
        )
    }

    #[sqlx::test(migrator = "iam_database::MIGRATOR")]
    async fn unified_login_returns_workspace_context_and_tenant_switch_scopes_both_tokens(
        pool: PgPool,
    ) {
        let fixture = Fixture::new(pool);
        let user = fixture.user("scoped.login").await;
        fixture.set_password(&user).await;
        let first = fixture.tenant("scoped-first").await;
        let second = fixture.tenant("scoped-second").await;
        fixture.add_member(first.id, user.id).await;
        fixture.add_member(second.id, user.id).await;

        let login = fixture
            .auth
            .login(user.username.clone(), password(TEST_PASSWORD), ip())
            .await
            .unwrap();
        assert_eq!(
            fixture
                .auth
                .verify_access_token(login.tokens.access_secret().expose_secret())
                .unwrap(),
            (user.id, None)
        );
        assert_eq!(
            fixture
                .codec()
                .verify_refresh(login.tokens.refresh_secret().expose_secret()),
            Ok((user.id, None))
        );
        assert_eq!(login.context.workspaces.len(), 2);
        assert_eq!(
            login.context.workspaces[0].id,
            format!("tenant:{}", first.id)
        );
        assert_eq!(
            login.context.workspaces[1].id,
            format!("tenant:{}", second.id)
        );
        assert_eq!(login.context.workspaces[0].scope, WorkspaceScope::Tenant);
        assert_eq!(login.context.workspaces[0].tenant_id, Some(first.id));
        assert_eq!(login.context.workspaces[1].tenant_id, Some(second.id));
        assert_eq!(login.context.workspaces[0].name, "scoped-first");
        assert_eq!(login.context.workspaces[1].name, "scoped-second");
        assert_eq!(
            login.context.default_workspace_id.as_deref(),
            Some(format!("tenant:{}", first.id).as_str())
        );

        let switched = fixture
            .auth
            .switch_tenant(user.id, second.id)
            .await
            .unwrap();
        assert_eq!(
            fixture
                .auth
                .verify_access_token(switched.tokens.access_secret().expose_secret())
                .unwrap(),
            (user.id, Some(second.id))
        );
        assert_eq!(
            fixture
                .codec()
                .verify_refresh(switched.tokens.refresh_secret().expose_secret()),
            Ok((user.id, Some(second.id)))
        );
        assert_eq!(
            switched.context.default_workspace_id,
            Some(format!("tenant:{}", second.id))
        );
        assert_eq!(switched.context.workspaces, login.context.workspaces);

        let switched_again = fixture.auth.switch_tenant(user.id, first.id).await.unwrap();
        assert_eq!(
            fixture
                .auth
                .verify_access_token(switched_again.tokens.access_secret().expose_secret())
                .unwrap(),
            (user.id, Some(first.id))
        );
        assert_eq!(
            switched_again.context.default_workspace_id,
            Some(format!("tenant:{}", first.id))
        );
    }

    #[sqlx::test(migrator = "iam_database::MIGRATOR")]
    async fn tenant_switch_requires_active_membership_without_leaking_state(pool: PgPool) {
        let fixture = Fixture::new(pool);
        let user = fixture.user("unavailable.login").await;
        fixture.set_password(&user).await;
        let other = fixture.tenant("unavailable-other").await;
        let login = fixture
            .auth
            .login(user.username.clone(), password(TEST_PASSWORD), ip())
            .await
            .unwrap();
        assert!(login.context.workspaces.is_empty());
        assert_eq!(login.context.default_workspace_id, None);

        let unknown_tenant = fixture.ids.next_id().unwrap();
        for tenant_id in [unknown_tenant, other.id] {
            let error = fixture
                .auth
                .switch_tenant(user.id, tenant_id)
                .await
                .err()
                .unwrap();
            assert!(matches!(error, AuthError::TenantAccessDenied));
        }

        let wrong_password = fixture
            .auth
            .login(
                user.username.clone(),
                password("wrong-login-password"),
                ip(),
            )
            .await
            .err()
            .unwrap();
        assert!(matches!(wrong_password, AuthError::InvalidCredentials));

        let member = fixture.add_member(other.id, user.id).await;
        fixture
            .member_commands
            .update_trusted(
                other.id,
                member.id,
                crate::MemberChanges {
                    status: Some(crate::MemberStatus::Disabled),
                },
                actor(&fixture.ids),
            )
            .await
            .unwrap();
        let error = fixture
            .auth
            .switch_tenant(user.id, other.id)
            .await
            .err()
            .unwrap();
        assert!(matches!(error, AuthError::TenantAccessDenied));
    }

    #[sqlx::test(migrator = "iam_database::MIGRATOR")]
    async fn platform_admin_without_membership_logs_in_without_tenant_scope(pool: PgPool) {
        let ids = Arc::new(SnowflakeGenerator::new(63).unwrap());
        let services = crate::Services::new(
            pool.clone(),
            ids.clone(),
            SecretString::from(TEST_SECRET.to_owned()),
            100,
        );
        let user = services
            .user
            .create(
                NewUser {
                    username: "platform.login".into(),
                    email: "platform.login@example.com".into(),
                    display_name: None,
                },
                actor(&ids),
            )
            .await
            .unwrap();
        services
            .credential_commands
            .set_password(
                user.id,
                SecretString::from(TEST_PASSWORD.to_owned()),
                actor(&ids),
            )
            .await
            .unwrap();
        let platform_role = services
            .role
            .create_platform(
                crate::NewRole {
                    code: "platform_login".into(),
                    name: "Platform Login".into(),
                    description: None,
                },
                actor(&ids),
            )
            .await
            .unwrap();
        services
            .role
            .assign_platform_user_role(user.id, platform_role.id, actor(&ids))
            .await
            .unwrap();

        let session = services
            .auth
            .login(user.username.clone(), password(TEST_PASSWORD), ip())
            .await
            .unwrap();
        let pair = &session.tokens;
        assert_eq!(
            services
                .auth
                .verify_access_token(pair.access_secret().expose_secret())
                .unwrap(),
            (user.id, None)
        );
        assert_eq!(session.context.workspaces.len(), 1);
        assert_eq!(session.context.workspaces[0].id, "platform");
        assert_eq!(
            session.context.workspaces[0].scope,
            WorkspaceScope::Platform
        );
        assert_eq!(session.context.workspaces[0].tenant_id, None);
        assert_eq!(session.context.workspaces[0].name, "平台管理中心");
        assert_eq!(
            session.context.default_workspace_id.as_deref(),
            Some("platform")
        );
        assert!(
            services
                .role
                .has_active_platform_role(user.id)
                .await
                .unwrap()
        );

        services
            .user
            .update(
                user.id,
                UserChanges {
                    display_name: Some(Some("Platform User".into())),
                    ..Default::default()
                },
                actor(&ids),
            )
            .await
            .unwrap();
        let tenant = services
            .tenant
            .create(
                NewTenant {
                    code: "platform-tenant".into(),
                    name: "Platform Tenant".into(),
                },
                actor(&ids),
            )
            .await
            .unwrap();
        services
            .member_commands
            .add_trusted(tenant.id, NewMember { user_id: user.id }, actor(&ids))
            .await
            .unwrap();

        let mixed = services
            .auth
            .login(user.username.clone(), password(TEST_PASSWORD), ip())
            .await
            .unwrap();
        assert_eq!(mixed.context.user.name, "Platform User");
        assert_eq!(mixed.context.workspaces.len(), 2);
        assert_eq!(mixed.context.workspaces[0].id, "platform");
        assert_eq!(
            mixed.context.workspaces[1].id,
            format!("tenant:{}", tenant.id)
        );
        assert_eq!(mixed.context.workspaces[1].name, "Platform Tenant");
        assert_eq!(
            mixed.context.default_workspace_id,
            Some(format!("tenant:{}", tenant.id))
        );
    }

    #[sqlx::test(migrator = "iam_database::MIGRATOR")]
    async fn refresh_preserves_the_refresh_token_tenant_scope(pool: PgPool) {
        let fixture = Fixture::new(pool);
        let user = fixture.user("scoped.refresh").await;
        fixture.set_password(&user).await;
        let tenant = fixture.tenant("scoped-refresh").await;
        fixture.add_member(tenant.id, user.id).await;

        let login = fixture
            .auth
            .login(user.username.clone(), password(TEST_PASSWORD), ip())
            .await
            .unwrap();
        let scoped = fixture
            .auth
            .switch_tenant(user.id, tenant.id)
            .await
            .unwrap();
        let refreshed = fixture
            .auth
            .refresh(scoped.tokens.refresh_secret().clone())
            .await
            .unwrap();
        assert_eq!(
            fixture
                .auth
                .verify_access_token(refreshed.expose_secret())
                .unwrap(),
            (user.id, Some(tenant.id))
        );

        let refreshed = fixture
            .auth
            .refresh(login.tokens.refresh_secret().clone())
            .await
            .unwrap();
        assert_eq!(
            fixture
                .auth
                .verify_access_token(refreshed.expose_secret())
                .unwrap(),
            (user.id, None)
        );
    }
}
