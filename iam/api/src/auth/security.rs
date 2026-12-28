use super::service::AuthService;
use crate::{MemberService, UserService, UserStatus};
use iam_core::{
    IdentityEvidence, Principal, PrincipalScope, SecurityBackend, SecurityError, SnowflakeId,
};

#[derive(Clone)]
pub(crate) struct JwtSecurityBackend {
    auth: AuthService,
    users: UserService,
    members: MemberService,
}

impl JwtSecurityBackend {
    pub(crate) fn new(auth: AuthService, users: UserService, members: MemberService) -> Self {
        Self {
            auth,
            users,
            members,
        }
    }
}

impl SecurityBackend for JwtSecurityBackend {
    async fn authenticate(&self, bearer: Option<&str>) -> Result<IdentityEvidence, SecurityError> {
        let token = bearer
            .filter(|token| !token.is_empty() && token.len() <= 4096)
            .ok_or(SecurityError::Unauthorized)?;
        let user_id = self
            .auth
            .verify_access_token(token)
            .map_err(|_| SecurityError::Unauthorized)?;
        Ok(IdentityEvidence {
            user_id,
            session_id: None,
            platform: false,
            internal: false,
        })
    }

    async fn validate_user(&self, user_id: SnowflakeId) -> Result<(), SecurityError> {
        let user = self
            .users
            .get(user_id)
            .await
            .map_err(|_| SecurityError::Forbidden)?;
        if user.status == UserStatus::Active {
            Ok(())
        } else {
            Err(SecurityError::Forbidden)
        }
    }

    async fn membership(
        &self,
        user: SnowflakeId,
        tenant: SnowflakeId,
    ) -> Result<SnowflakeId, SecurityError> {
        self.members
            .resolve_active_membership(user, tenant)
            .await
            .map_err(|_| SecurityError::TenantDenied)
    }

    async fn authorize(
        &self,
        principal: &Principal,
        permission: &str,
    ) -> Result<(), SecurityError> {
        if principal.scope() == PrincipalScope::Authenticated && permission.is_empty() {
            Ok(())
        } else {
            Err(SecurityError::Forbidden)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        AuditActor, MemberChanges, MemberStatus, NewMember, NewTenant, NewUser, Services,
        TenantStatus,
    };
    use axum::{
        body::Body,
        http::{Request, StatusCode, header},
        routing::get,
    };
    use iam_core::{RequestId, RoutePolicy, Security, SnowflakeGenerator};
    use iam_database::{PgPool, PgPoolOptions};
    use iam_http::{HttpOptions, PolicyRouter, policy_route, protect};
    use secrecy::{ExposeSecret, SecretString};
    use std::sync::{Arc, Mutex, atomic::AtomicUsize, atomic::Ordering};
    use tower::ServiceExt;

    const TEST_SECRET: &str = "security-t2v8-u2m6c9-l27ndwl1-zuxc62j7eqv2m7p6vcn85r4u9f";

    fn backend() -> JwtSecurityBackend {
        let pool = PgPoolOptions::new()
            .connect_lazy("postgres://unused@127.0.0.1:1/offline")
            .unwrap();
        let ids = Arc::new(SnowflakeGenerator::new(61).unwrap());
        let services = Services::new(pool, ids, SecretString::from(TEST_SECRET.to_owned()), 100);
        JwtSecurityBackend::new(
            services.auth.clone(),
            services.user.clone(),
            services.member.clone(),
        )
    }

    #[tokio::test]
    async fn authenticates_only_access_tokens_as_ordinary_users() {
        let codec = super::super::token::JwtCodec::new(&SecretString::from(TEST_SECRET.to_owned()));
        let user_id: SnowflakeId = "9007199254740993".parse().unwrap();
        let pair = codec.issue_pair(user_id).unwrap();
        let access = pair.access_secret().expose_secret();
        let refresh = pair.refresh_secret().expose_secret();
        let security = Security::new(backend());

        let identity = security.authenticate(Some(access)).await.unwrap();
        assert_eq!(identity.user_id(), user_id);

        assert!(matches!(
            security.authenticate(None).await,
            Err(SecurityError::Unauthorized)
        ));
        assert!(matches!(
            security.authenticate(Some(refresh)).await,
            Err(SecurityError::Unauthorized)
        ));
        assert!(matches!(
            security
                .verify(RoutePolicy::Authenticated, Some("forged"), None, "")
                .await,
            Err(SecurityError::Unauthorized)
        ));
    }

    #[sqlx::test(migrator = "iam_database::MIGRATOR")]
    async fn invalid_authentication_precedes_limit_and_authorization(pool: PgPool) {
        #[derive(Clone)]
        struct Counting {
            inner: JwtSecurityBackend,
            authorize_calls: Arc<AtomicUsize>,
        }
        impl SecurityBackend for Counting {
            async fn authenticate(
                &self,
                bearer: Option<&str>,
            ) -> Result<IdentityEvidence, SecurityError> {
                self.inner.authenticate(bearer).await
            }
            async fn validate_user(&self, user_id: SnowflakeId) -> Result<(), SecurityError> {
                self.inner.validate_user(user_id).await
            }
            async fn membership(
                &self,
                user: SnowflakeId,
                tenant: SnowflakeId,
            ) -> Result<SnowflakeId, SecurityError> {
                self.inner.membership(user, tenant).await
            }
            async fn authorize(
                &self,
                principal: &Principal,
                permission: &str,
            ) -> Result<(), SecurityError> {
                self.authorize_calls.fetch_add(1, Ordering::Relaxed);
                self.inner.authorize(principal, permission).await
            }
        }

        let ids = Arc::new(SnowflakeGenerator::new(61).unwrap());
        let services = Services::new(
            pool,
            ids.clone(),
            SecretString::from(TEST_SECRET.to_owned()),
            100,
        );
        let user = services
            .user
            .create(
                NewUser {
                    username: "limit.order".into(),
                    email: "limit.order@example.com".into(),
                    display_name: None,
                },
                AuditActor {
                    request_id: RequestId::now_v7(),
                    actor_id: ids.next_id().unwrap(),
                },
            )
            .await
            .unwrap();
        let backend = JwtSecurityBackend::new(
            services.auth.clone(),
            services.user.clone(),
            services.member.clone(),
        );
        let codec = super::super::token::JwtCodec::new(&SecretString::from(TEST_SECRET.to_owned()));
        let access = codec.issue_access(user.id).unwrap();
        let authorize_calls = Arc::new(AtomicUsize::new(0));
        let security = Arc::new(Security::new(Counting {
            inner: backend,
            authorize_calls: authorize_calls.clone(),
        }));
        let handler_calls = Arc::new(AtomicUsize::new(0));
        let calls = handler_calls.clone();
        let handler = move || {
            let calls = calls.clone();
            async move {
                calls.fetch_add(1, Ordering::Relaxed);
                "ok"
            }
        };
        let router = protect(
            PolicyRouter::new().route(
                "/authenticated",
                policy_route(get(handler), security, RoutePolicy::Authenticated, ""),
            ),
            HttpOptions {
                subject_rate: 1,
                ..Default::default()
            },
        )
        .unwrap();
        let request = |token: Option<&str>| {
            let mut builder = Request::builder().uri("/authenticated");
            if let Some(token) = token {
                builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
            }
            builder.body(Body::empty()).unwrap()
        };

        let denied = router
            .clone()
            .oneshot(request(Some("forged")))
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(authorize_calls.load(Ordering::Relaxed), 0);
        assert_eq!(handler_calls.load(Ordering::Relaxed), 0);

        let allowed = router
            .clone()
            .oneshot(request(Some(access.expose_secret())))
            .await
            .unwrap();
        assert_eq!(allowed.status(), StatusCode::OK);
        assert_eq!(authorize_calls.load(Ordering::Relaxed), 1);
        assert_eq!(handler_calls.load(Ordering::Relaxed), 1);

        let limited = router
            .oneshot(request(Some(access.expose_secret())))
            .await
            .unwrap();
        assert_eq!(limited.status(), StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(authorize_calls.load(Ordering::Relaxed), 1);
        assert_eq!(handler_calls.load(Ordering::Relaxed), 1);
    }

    #[sqlx::test(migrator = "iam_database::MIGRATOR")]
    async fn production_membership_resolves_active_members_and_denies_otherwise(pool: PgPool) {
        let ids = Arc::new(SnowflakeGenerator::new(61).unwrap());
        let services = Services::new(
            pool,
            ids.clone(),
            SecretString::from(TEST_SECRET.to_owned()),
            100,
        );
        let actor = AuditActor {
            request_id: RequestId::now_v7(),
            actor_id: ids.next_id().unwrap(),
        };
        let tenant = services
            .tenant
            .create(
                NewTenant {
                    code: "jwt-membership".into(),
                    name: "JWT Membership".into(),
                },
                actor,
            )
            .await
            .unwrap();
        let user = services
            .user
            .create(
                NewUser {
                    username: "jwt.member".into(),
                    email: "jwt.member@example.com".into(),
                    display_name: None,
                },
                actor,
            )
            .await
            .unwrap();
        let member = services
            .member
            .add_for_platform(tenant.id, NewMember { user_id: user.id }, actor)
            .await
            .unwrap();
        let backend = JwtSecurityBackend::new(
            services.auth.clone(),
            services.user.clone(),
            services.member.clone(),
        );
        let security = Security::new(backend.clone());
        let codec = super::super::token::JwtCodec::new(&SecretString::from(TEST_SECRET.to_owned()));
        let pair = codec.issue_pair(user.id).unwrap();
        let access = pair.access_secret().expose_secret();
        let missing_user_id = ids.next_id().unwrap();
        let missing_access = codec.issue_access(missing_user_id).unwrap();

        assert!(backend.validate_user(user.id).await.is_ok());
        assert!(matches!(
            backend.validate_user(missing_user_id).await,
            Err(SecurityError::Forbidden)
        ));
        assert!(matches!(
            security
                .establish(
                    RoutePolicy::Authenticated,
                    Some(missing_access.expose_secret()),
                    None,
                )
                .await,
            Err(SecurityError::Forbidden)
        ));
        assert!(matches!(
            security
                .establish(
                    RoutePolicy::Tenant,
                    Some(missing_access.expose_secret()),
                    Some(tenant.id),
                )
                .await,
            Err(SecurityError::TenantDenied)
        ));

        let principal = security
            .establish(RoutePolicy::Tenant, Some(access), Some(tenant.id))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(principal.scope(), PrincipalScope::Tenant);
        assert_eq!(principal.tenant().unwrap().tenant_id(), tenant.id);
        assert_eq!(principal.tenant().unwrap().member_id(), member.id);
        assert_eq!(
            security
                .verify(RoutePolicy::Authenticated, Some(access), None, "")
                .await
                .unwrap()
                .unwrap()
                .scope(),
            PrincipalScope::Authenticated
        );
        assert!(matches!(
            security
                .verify(
                    RoutePolicy::Authenticated,
                    Some(access),
                    None,
                    "platform.users.read",
                )
                .await,
            Err(SecurityError::Forbidden)
        ));

        assert!(matches!(
            security
                .verify(
                    RoutePolicy::Tenant,
                    Some(access),
                    Some(tenant.id),
                    "tenant.members.read",
                )
                .await,
            Err(SecurityError::Forbidden)
        ));
        assert!(matches!(
            security
                .establish(RoutePolicy::Platform, Some(access), None)
                .await,
            Err(SecurityError::Forbidden)
        ));

        services
            .member
            .update_for_platform(
                tenant.id,
                member.id,
                MemberChanges {
                    status: Some(MemberStatus::Disabled),
                },
                actor,
            )
            .await
            .unwrap();
        assert!(matches!(
            security
                .establish(RoutePolicy::Tenant, Some(access), Some(tenant.id))
                .await,
            Err(SecurityError::TenantDenied)
        ));

        services
            .member
            .update_for_platform(
                tenant.id,
                member.id,
                MemberChanges {
                    status: Some(MemberStatus::Active),
                },
                actor,
            )
            .await
            .unwrap();
        services
            .member
            .update_for_platform(
                tenant.id,
                member.id,
                MemberChanges {
                    status: Some(MemberStatus::Removed),
                },
                actor,
            )
            .await
            .unwrap();
        assert!(matches!(
            security
                .establish(RoutePolicy::Tenant, Some(access), Some(tenant.id))
                .await,
            Err(SecurityError::TenantDenied)
        ));
        services
            .member
            .restore_for_platform(tenant.id, member.id, actor)
            .await
            .unwrap();
        services
            .user
            .update(
                user.id,
                crate::UserChanges {
                    status: Some(crate::UserStatus::Disabled),
                    ..Default::default()
                },
                actor,
            )
            .await
            .unwrap();
        assert!(matches!(
            backend.validate_user(user.id).await,
            Err(SecurityError::Forbidden)
        ));
        assert!(matches!(
            security
                .verify(RoutePolicy::Authenticated, Some(access), None, "")
                .await,
            Err(SecurityError::Forbidden)
        ));
        assert!(matches!(
            security
                .establish(RoutePolicy::Tenant, Some(access), Some(tenant.id))
                .await,
            Err(SecurityError::TenantDenied)
        ));

        services
            .user
            .update(
                user.id,
                crate::UserChanges {
                    status: Some(crate::UserStatus::Active),
                    ..Default::default()
                },
                actor,
            )
            .await
            .unwrap();
        services
            .tenant
            .update(
                tenant.id,
                crate::TenantChanges {
                    name: None,
                    status: Some(TenantStatus::Disabled),
                },
                actor,
            )
            .await
            .unwrap();
        assert!(matches!(
            security
                .establish(RoutePolicy::Tenant, Some(access), Some(tenant.id))
                .await,
            Err(SecurityError::TenantDenied)
        ));
    }

    #[tokio::test]
    async fn authentication_membership_limit_and_authorization_order_is_enforced() {
        #[derive(Clone)]
        struct Recording {
            events: Arc<Mutex<Vec<&'static str>>>,
        }
        impl SecurityBackend for Recording {
            async fn authenticate(
                &self,
                bearer: Option<&str>,
            ) -> Result<IdentityEvidence, SecurityError> {
                self.events.lock().unwrap().push("authenticate");
                if bearer != Some("verified") {
                    return Err(SecurityError::Unauthorized);
                }
                Ok(IdentityEvidence {
                    user_id: "9007199254740993".parse().unwrap(),
                    session_id: None,
                    platform: false,
                    internal: false,
                })
            }
            async fn validate_user(&self, _: SnowflakeId) -> Result<(), SecurityError> {
                self.events.lock().unwrap().push("validate_user");
                Ok(())
            }
            async fn membership(
                &self,
                _: SnowflakeId,
                tenant: SnowflakeId,
            ) -> Result<SnowflakeId, SecurityError> {
                self.events.lock().unwrap().push("membership");
                if tenant.get() != 2 {
                    return Err(SecurityError::TenantDenied);
                }
                Ok("9007199254740994".parse().unwrap())
            }
            async fn authorize(
                &self,
                _: &Principal,
                permission: &str,
            ) -> Result<(), SecurityError> {
                self.events.lock().unwrap().push("authorize");
                if permission == "tenant.members.read" {
                    Ok(())
                } else {
                    Err(SecurityError::Forbidden)
                }
            }
        }

        let events = Arc::new(Mutex::new(Vec::new()));
        let security = Arc::new(Security::new(Recording {
            events: events.clone(),
        }));
        let handler_calls = Arc::new(AtomicUsize::new(0));
        let calls = handler_calls.clone();
        let handler = move || {
            let calls = calls.clone();
            async move {
                calls.fetch_add(1, Ordering::Relaxed);
                "ok"
            }
        };
        let router = protect(
            PolicyRouter::new().route(
                "/tenant",
                policy_route(
                    get(handler),
                    security,
                    RoutePolicy::Tenant,
                    "tenant.members.read",
                ),
            ),
            HttpOptions {
                subject_rate: 1,
                ..Default::default()
            },
        )
        .unwrap();
        let request = |token: Option<&str>| {
            let mut builder = Request::builder().uri("/tenant").header("x-tenant-id", "2");
            if let Some(token) = token {
                builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
            }
            builder.body(Body::empty()).unwrap()
        };

        let denied = router
            .clone()
            .oneshot(request(Some("forged")))
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(*events.lock().unwrap(), vec!["authenticate"]);
        assert_eq!(handler_calls.load(Ordering::Relaxed), 0);

        events.lock().unwrap().clear();
        let allowed = router
            .clone()
            .oneshot(request(Some("verified")))
            .await
            .unwrap();
        assert_eq!(allowed.status(), StatusCode::OK);
        assert_eq!(
            *events.lock().unwrap(),
            vec!["authenticate", "validate_user", "membership", "authorize"]
        );
        assert_eq!(handler_calls.load(Ordering::Relaxed), 1);

        let limited = router.oneshot(request(Some("verified"))).await.unwrap();
        assert_eq!(limited.status(), StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(
            *events.lock().unwrap(),
            vec![
                "authenticate",
                "validate_user",
                "membership",
                "authorize",
                "authenticate",
                "validate_user",
                "membership"
            ]
        );
        assert_eq!(handler_calls.load(Ordering::Relaxed), 1);
    }
}
