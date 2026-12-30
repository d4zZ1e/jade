use crate::auth::{
    domain::TokenPair,
    error::{AuthError, TokenError},
    limiter::LoginLimiter,
    token::JwtCodec,
};
use crate::{CredentialError, CredentialService, UserError, UserStatus};
use iam_database::PgPool;
use iam_http::SnowflakeId;
use secrecy::{ExposeSecret, SecretString};
use std::{
    collections::hash_map::DefaultHasher,
    hash::{Hash, Hasher},
    net::IpAddr,
};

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
        tenant_id: Option<SnowflakeId>,
        client_ip: IpAddr,
    ) -> Result<TokenPair, AuthError> {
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

        let eligible_user_id = match normalized {
            Ok(username) => {
                let lookup = match self.pool.acquire().await {
                    Ok(mut connection) => {
                        crate::user::tx::find_by_normalized_username(&mut connection, &username)
                            .await
                    }
                    Err(_) => Err(UserError::Internal),
                };
                match lookup {
                    Ok(Some(user)) if user.status == UserStatus::Active => Some(user.id),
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

        let Some(user_id) = eligible_user_id.filter(|_| verified) else {
            tracing::warn!(
                event = "authentication.login_failed",
                reason = "invalid_credentials",
                "login rejected"
            );
            return Err(AuthError::InvalidCredentials);
        };
        let tenant_id = match tenant_id {
            Some(tenant_id) => {
                let valid = match self.pool.acquire().await {
                    Ok(mut connection) => matches!(
                        crate::member::tx::resolve_active_membership(
                            &mut connection,
                            tenant_id,
                            user_id,
                            false,
                        )
                        .await,
                        Ok(Some(_))
                    ),
                    Err(_) => false,
                };
                if !valid {
                    tracing::warn!(
                        event = "authentication.login_failed",
                        reason = "invalid_credentials",
                        "login rejected"
                    );
                    return Err(AuthError::InvalidCredentials);
                }
                Some(tenant_id)
            }
            None => None,
        };
        match self.codec.issue_pair(user_id, tenant_id) {
            Ok(pair) => {
                tracing::info!(
                    event = "authentication.login_succeeded",
                    user_id = %user_id,
                    "login succeeded"
                );
                Ok(pair)
            }
            Err(TokenError::Signing | TokenError::Invalid) => {
                crate::error::internal("authentication.token_issue");
                tracing::error!(
                    event = "authentication.token_issue_failed",
                    "login token issuance failed"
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
                .add_for_platform(tenant_id, NewMember { user_id }, actor(&self.ids))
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

        let pair = fixture
            .auth
            .login("  ALICE.LOGIN ".into(), password(TEST_PASSWORD), None, ip())
            .await
            .unwrap();
        assert_eq!(
            fixture
                .auth
                .verify_access_token(pair.access_secret().expose_secret())
                .unwrap(),
            (active.id, None)
        );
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
                .login(username.into(), secret, None, ip())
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
        let pair = fixture
            .auth
            .login(user.username.clone(), password(TEST_PASSWORD), None, ip())
            .await
            .unwrap();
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
                    .login(
                        "nonexistent.limit".into(),
                        password(TEST_PASSWORD),
                        None,
                        ip(),
                    )
                    .await,
                Err(AuthError::InvalidCredentials)
            ));
        }
        let limited = fixture
            .auth
            .login(
                "nonexistent.limit".into(),
                password(TEST_PASSWORD),
                None,
                ip(),
            )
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
    async fn login_scopes_tokens_to_the_explicitly_selected_tenant(pool: PgPool) {
        let fixture = Fixture::new(pool);
        let user = fixture.user("scoped.login").await;
        fixture.set_password(&user).await;
        let tenant = fixture.tenant("scoped-login").await;
        fixture.add_member(tenant.id, user.id).await;

        let pair = fixture
            .auth
            .login(
                user.username.clone(),
                password(TEST_PASSWORD),
                Some(tenant.id),
                ip(),
            )
            .await
            .unwrap();
        assert_eq!(
            fixture
                .auth
                .verify_access_token(pair.access_secret().expose_secret())
                .unwrap(),
            (user.id, Some(tenant.id))
        );
        assert_eq!(
            fixture
                .codec()
                .verify_refresh(pair.refresh_secret().expose_secret()),
            Ok((user.id, Some(tenant.id)))
        );

        let unscoped = fixture
            .auth
            .login(user.username.clone(), password(TEST_PASSWORD), None, ip())
            .await
            .unwrap();
        assert_eq!(
            fixture
                .auth
                .verify_access_token(unscoped.access_secret().expose_secret())
                .unwrap(),
            (user.id, None)
        );
        assert_eq!(
            fixture
                .codec()
                .verify_refresh(unscoped.refresh_secret().expose_secret()),
            Ok((user.id, None))
        );
    }

    #[sqlx::test(migrator = "iam_database::MIGRATOR")]
    async fn login_with_unavailable_tenant_reuses_invalid_credentials(pool: PgPool) {
        let fixture = Fixture::new(pool);
        let user = fixture.user("unavailable.login").await;
        fixture.set_password(&user).await;
        let other = fixture.tenant("unavailable-other").await;

        let unknown_tenant = fixture.ids.next_id().unwrap();
        for tenant_id in [unknown_tenant, other.id] {
            let error = fixture
                .auth
                .login(
                    user.username.clone(),
                    password(TEST_PASSWORD),
                    Some(tenant_id),
                    ip(),
                )
                .await
                .err()
                .unwrap();
            assert!(matches!(error, AuthError::InvalidCredentials));
        }

        let wrong_password = fixture
            .auth
            .login(
                user.username.clone(),
                password("wrong-login-password"),
                Some(other.id),
                ip(),
            )
            .await
            .err()
            .unwrap();
        assert!(matches!(wrong_password, AuthError::InvalidCredentials));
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

        let pair = services
            .auth
            .login(user.username.clone(), password(TEST_PASSWORD), None, ip())
            .await
            .unwrap();
        assert_eq!(
            services
                .auth
                .verify_access_token(pair.access_secret().expose_secret())
                .unwrap(),
            (user.id, None)
        );
        assert!(
            services
                .role
                .has_active_platform_role(user.id)
                .await
                .unwrap()
        );
    }

    #[sqlx::test(migrator = "iam_database::MIGRATOR")]
    async fn refresh_preserves_the_refresh_token_tenant_scope(pool: PgPool) {
        let fixture = Fixture::new(pool);
        let user = fixture.user("scoped.refresh").await;
        fixture.set_password(&user).await;
        let tenant = fixture.tenant("scoped-refresh").await;
        fixture.add_member(tenant.id, user.id).await;

        let scoped = fixture
            .auth
            .login(
                user.username.clone(),
                password(TEST_PASSWORD),
                Some(tenant.id),
                ip(),
            )
            .await
            .unwrap();
        let refreshed = fixture
            .auth
            .refresh(scoped.refresh_secret().clone())
            .await
            .unwrap();
        assert_eq!(
            fixture
                .auth
                .verify_access_token(refreshed.expose_secret())
                .unwrap(),
            (user.id, Some(tenant.id))
        );

        let unscoped = fixture
            .auth
            .login(user.username.clone(), password(TEST_PASSWORD), None, ip())
            .await
            .unwrap();
        let refreshed = fixture
            .auth
            .refresh(unscoped.refresh_secret().clone())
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
