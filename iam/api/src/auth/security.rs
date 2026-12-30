use crate::application::authentication::AuthService;
use crate::{AuthorizationService, MemberService, RoleService, UserService, UserStatus};
use iam_http::{
    IdentityEvidence, Principal, PrincipalScope, SecurityBackend, SecurityError, SnowflakeId,
};

#[derive(Clone)]
pub(crate) struct JwtSecurityBackend {
    auth: AuthService,
    users: UserService,
    members: MemberService,
    roles: RoleService,
    authorization: AuthorizationService,
}

impl JwtSecurityBackend {
    pub(crate) fn new(
        auth: AuthService,
        users: UserService,
        members: MemberService,
        roles: RoleService,
        authorization: AuthorizationService,
    ) -> Self {
        Self {
            auth,
            users,
            members,
            roles,
            authorization,
        }
    }
}

impl SecurityBackend for JwtSecurityBackend {
    async fn authenticate(&self, bearer: Option<&str>) -> Result<IdentityEvidence, SecurityError> {
        let token = bearer
            .filter(|token| !token.is_empty() && token.len() <= 4096)
            .ok_or(SecurityError::Unauthorized)?;
        let (user_id, tenant_id) = self
            .auth
            .verify_access_token(token)
            .map_err(|_| SecurityError::Unauthorized)?;
        Ok(IdentityEvidence {
            user_id,
            tenant_id,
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

    async fn platform_access(&self, user_id: SnowflakeId) -> Result<(), SecurityError> {
        match self.roles.has_active_platform_role(user_id).await {
            Ok(true) => Ok(()),
            Ok(false) | Err(_) => Err(SecurityError::Forbidden),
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
            self.authorization
                .authorize(principal, permission)
                .await
                .map_err(|_| SecurityError::Forbidden)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        AuditActor, MemberChanges, MemberStatus, NewMember, NewRole, NewTenant, NewUser,
        RoleChanges, RoleStatus, Services, TenantStatus,
    };
    use axum::{
        body::{Body, to_bytes},
        http::{Request, StatusCode, header},
        routing::get,
    };
    use iam_database::{PgPool, PgPoolOptions};
    use iam_http::{HttpOptions, PolicyRouter, policy_route, protect};
    use iam_http::{RequestId, RoutePolicy, Security, SnowflakeGenerator};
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
        backend_for(&services)
    }

    fn backend_for(services: &Services) -> JwtSecurityBackend {
        JwtSecurityBackend::new(
            services.auth.clone(),
            services.user.clone(),
            services.member.clone(),
            services.role.clone(),
            services.authorization.clone(),
        )
    }

    #[tokio::test]
    async fn authenticates_only_access_tokens_as_ordinary_users() {
        let codec = super::super::token::JwtCodec::new(&SecretString::from(TEST_SECRET.to_owned()));
        let user_id: SnowflakeId = "9007199254740993".parse().unwrap();
        let pair = codec.issue_pair(user_id, None).unwrap();
        let access = pair.access_secret().expose_secret();
        let refresh = pair.refresh_secret().expose_secret();
        let security = Security::new(backend());

        let identity = security.authenticate(Some(access)).await.unwrap();
        assert_eq!(identity.user_id(), user_id);
        assert_eq!(identity.tenant_id(), None);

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
                .verify(RoutePolicy::Authenticated, Some("forged"), "")
                .await,
            Err(SecurityError::Unauthorized)
        ));
    }

    #[tokio::test]
    async fn authenticates_the_tenant_scope_carried_by_the_token() {
        let codec = super::super::token::JwtCodec::new(&SecretString::from(TEST_SECRET.to_owned()));
        let user_id: SnowflakeId = "9007199254740993".parse().unwrap();
        let tenant_id: SnowflakeId = "9007199254740994".parse().unwrap();
        let access = codec.issue_access(user_id, Some(tenant_id)).unwrap();
        let security = Security::new(backend());

        let identity = security
            .authenticate(Some(access.expose_secret()))
            .await
            .unwrap();
        assert_eq!(identity.user_id(), user_id);
        assert_eq!(identity.tenant_id(), Some(tenant_id));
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
            async fn platform_access(&self, user_id: SnowflakeId) -> Result<(), SecurityError> {
                self.inner.platform_access(user_id).await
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
        let backend = backend_for(&services);
        let codec = super::super::token::JwtCodec::new(&SecretString::from(TEST_SECRET.to_owned()));
        let access = codec.issue_access(user.id, None).unwrap();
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
            .member_commands
            .add_for_platform(tenant.id, NewMember { user_id: user.id }, actor)
            .await
            .unwrap();
        let backend = backend_for(&services);
        let security = Security::new(backend.clone());
        let codec = super::super::token::JwtCodec::new(&SecretString::from(TEST_SECRET.to_owned()));
        let pair = codec.issue_pair(user.id, Some(tenant.id)).unwrap();
        let access = pair.access_secret().expose_secret();
        let missing_user_id = ids.next_id().unwrap();
        let missing_access = codec
            .issue_access(missing_user_id, Some(tenant.id))
            .unwrap();

        assert!(backend.validate_user(user.id).await.is_ok());
        assert!(matches!(
            backend.validate_user(missing_user_id).await,
            Err(SecurityError::Forbidden)
        ));
        assert!(matches!(
            security
                .establish(
                    RoutePolicy::Authenticated,
                    Some(missing_access.expose_secret())
                )
                .await,
            Err(SecurityError::Forbidden)
        ));
        assert!(matches!(
            security
                .establish(RoutePolicy::Tenant, Some(missing_access.expose_secret()))
                .await,
            Err(SecurityError::TenantDenied)
        ));

        let principal = security
            .establish(RoutePolicy::Tenant, Some(access))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(principal.scope(), PrincipalScope::Tenant);
        assert_eq!(principal.tenant().unwrap().tenant_id(), tenant.id);
        assert_eq!(principal.tenant().unwrap().member_id(), member.id);
        assert_eq!(
            security
                .verify(RoutePolicy::Authenticated, Some(access), "")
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
                    "platform:user:read"
                )
                .await,
            Err(SecurityError::Forbidden)
        ));

        assert!(matches!(
            security
                .verify(RoutePolicy::Tenant, Some(access), "iam:member:read")
                .await,
            Err(SecurityError::Forbidden)
        ));
        assert!(matches!(
            security
                .establish(RoutePolicy::Platform, Some(access))
                .await,
            Err(SecurityError::Forbidden)
        ));

        services
            .member_commands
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
            security.establish(RoutePolicy::Tenant, Some(access)).await,
            Err(SecurityError::TenantDenied)
        ));

        services
            .member_commands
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
            .member_commands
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
            security.establish(RoutePolicy::Tenant, Some(access)).await,
            Err(SecurityError::TenantDenied)
        ));
        services
            .member_commands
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
                .verify(RoutePolicy::Authenticated, Some(access), "")
                .await,
            Err(SecurityError::Forbidden)
        ));
        assert!(matches!(
            security.establish(RoutePolicy::Tenant, Some(access)).await,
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
            security.establish(RoutePolicy::Tenant, Some(access)).await,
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
                    tenant_id: Some("2".parse().unwrap()),
                    internal: false,
                })
            }
            async fn validate_user(&self, _: SnowflakeId) -> Result<(), SecurityError> {
                self.events.lock().unwrap().push("validate_user");
                Ok(())
            }
            async fn platform_access(&self, _: SnowflakeId) -> Result<(), SecurityError> {
                Err(SecurityError::Forbidden)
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
                if permission == "iam:member:read" {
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
                    "iam:member:read",
                ),
            ),
            HttpOptions {
                subject_rate: 1,
                ..Default::default()
            },
        )
        .unwrap();
        let request = |token: Option<&str>| {
            let mut builder = Request::builder().uri("/tenant");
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

    fn test_services(pool: PgPool) -> (Services, Arc<SnowflakeGenerator>) {
        let ids = Arc::new(SnowflakeGenerator::new(61).unwrap());
        let services = Services::new(
            pool,
            ids.clone(),
            SecretString::from(TEST_SECRET.to_owned()),
            100,
        );
        (services, ids)
    }

    async fn response_problem_code(response: axum::response::Response) -> String {
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let body: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        body["code"].as_str().unwrap().to_owned()
    }

    async fn ok_handler() -> &'static str {
        "ok"
    }

    #[sqlx::test(migrator = "iam_database::MIGRATOR")]
    async fn production_authorization_uses_live_casbin_domains_and_active_assignments(
        pool: PgPool,
    ) {
        let (services, ids) = test_services(pool);
        services.catalog.sync().await.unwrap();
        let actor = AuditActor {
            request_id: RequestId::now_v7(),
            actor_id: ids.next_id().unwrap(),
        };
        let tenant = services
            .tenant
            .create(
                NewTenant {
                    code: "security.authz".into(),
                    name: "Security Authz".into(),
                },
                actor,
            )
            .await
            .unwrap();
        let user = services
            .user
            .create(
                NewUser {
                    username: "security.authz".into(),
                    email: "security.authz@example.com".into(),
                    display_name: None,
                },
                actor,
            )
            .await
            .unwrap();
        let codec = super::super::token::JwtCodec::new(&SecretString::from(TEST_SECRET.to_owned()));
        let access = codec.issue_access(user.id, Some(tenant.id)).unwrap();
        let token = access.expose_secret();
        let backend = backend_for(&services);
        let security = Security::new(backend.clone());

        assert!(matches!(
            backend.platform_access(user.id).await,
            Err(SecurityError::Forbidden)
        ));
        assert!(matches!(
            security
                .verify(RoutePolicy::Platform, Some(token), "platform:user:read")
                .await,
            Err(SecurityError::Forbidden)
        ));

        let platform_role = services
            .role
            .create_platform(
                NewRole {
                    code: "security_platform".into(),
                    name: "Security Platform".into(),
                    description: None,
                },
                actor,
            )
            .await
            .unwrap();
        services
            .role
            .grant_permission_for_platform(platform_role.id, "platform:user:read", actor)
            .await
            .unwrap();
        assert!(matches!(
            backend.platform_access(user.id).await,
            Err(SecurityError::Forbidden)
        ));
        services
            .role
            .assign_platform_user_role(user.id, platform_role.id, actor)
            .await
            .unwrap();
        assert!(backend.platform_access(user.id).await.is_ok());
        security
            .verify(RoutePolicy::Platform, Some(token), "platform:user:read")
            .await
            .unwrap();
        assert!(matches!(
            security
                .verify(RoutePolicy::Platform, Some(token), "platform:user:create")
                .await,
            Err(SecurityError::Forbidden)
        ));

        let authenticated = security
            .verify(RoutePolicy::Authenticated, Some(token), "")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(authenticated.scope(), PrincipalScope::Authenticated);
        assert!(matches!(
            security
                .verify(
                    RoutePolicy::Authenticated,
                    Some(token),
                    "platform:user:read"
                )
                .await,
            Err(SecurityError::Forbidden)
        ));
        assert!(matches!(
            security
                .verify(RoutePolicy::Tenant, Some(token), "iam:member:read")
                .await,
            Err(SecurityError::TenantDenied)
        ));

        let member = services
            .member_commands
            .add_for_platform(tenant.id, NewMember { user_id: user.id }, actor)
            .await
            .unwrap();
        let principal = security
            .establish(RoutePolicy::Tenant, Some(token))
            .await
            .unwrap()
            .unwrap();
        let context = principal.tenant().unwrap().clone();
        assert_eq!(context.member_id(), member.id);
        assert!(matches!(
            security.authorize(&principal, "iam:member:read").await,
            Err(SecurityError::Forbidden)
        ));
        assert!(matches!(
            security.authorize(&principal, "platform:user:read").await,
            Err(SecurityError::Forbidden)
        ));

        let tenant_role = services
            .role
            .create_for_tenant(
                &context,
                NewRole {
                    code: "security_tenant".into(),
                    name: "Security Tenant".into(),
                    description: None,
                },
                RequestId::now_v7(),
            )
            .await
            .unwrap();
        services
            .role
            .grant_permission_for_tenant(
                &context,
                tenant_role.id,
                "iam:member:read",
                RequestId::now_v7(),
            )
            .await
            .unwrap();
        services
            .role
            .assign_member_role_for_tenant(&context, member.id, tenant_role.id, RequestId::now_v7())
            .await
            .unwrap();
        security
            .authorize(&principal, "iam:member:read")
            .await
            .unwrap();
        assert!(matches!(
            security.authorize(&principal, "platform:user:read").await,
            Err(SecurityError::Forbidden)
        ));

        let loaded = services
            .role
            .get_for_tenant(&context, tenant_role.id)
            .await
            .unwrap();
        services
            .role
            .update_for_tenant(
                &context,
                tenant_role.id,
                RoleChanges {
                    name: None,
                    description: None,
                    status: Some(RoleStatus::Disabled),
                    version: loaded.version,
                },
                RequestId::now_v7(),
            )
            .await
            .unwrap();
        assert!(matches!(
            security.authorize(&principal, "iam:member:read").await,
            Err(SecurityError::Forbidden)
        ));

        let loaded = services.role.get_platform(platform_role.id).await.unwrap();
        services
            .role
            .update_platform(
                platform_role.id,
                RoleChanges {
                    name: None,
                    description: None,
                    status: Some(RoleStatus::Disabled),
                    version: loaded.version,
                },
                actor,
            )
            .await
            .unwrap();
        assert!(matches!(
            backend.platform_access(user.id).await,
            Err(SecurityError::Forbidden)
        ));
        assert!(matches!(
            security
                .verify(RoutePolicy::Platform, Some(token), "platform:user:read")
                .await,
            Err(SecurityError::Forbidden)
        ));
        security
            .verify(RoutePolicy::Authenticated, Some(token), "")
            .await
            .unwrap();
        assert!(matches!(
            security
                .verify(
                    RoutePolicy::Authenticated,
                    Some(token),
                    "platform:user:read"
                )
                .await,
            Err(SecurityError::Forbidden)
        ));
    }

    #[sqlx::test(migrator = "iam_database::MIGRATOR")]
    async fn production_http_gates_require_membership_and_keep_domains_separate(pool: PgPool) {
        let (services, ids) = test_services(pool);
        services.catalog.sync().await.unwrap();
        let actor = AuditActor {
            request_id: RequestId::now_v7(),
            actor_id: ids.next_id().unwrap(),
        };
        let tenant = services
            .tenant
            .create(
                NewTenant {
                    code: "security.http".into(),
                    name: "Security HTTP".into(),
                },
                actor,
            )
            .await
            .unwrap();
        let user = services
            .user
            .create(
                NewUser {
                    username: "security.http".into(),
                    email: "security.http@example.com".into(),
                    display_name: None,
                },
                actor,
            )
            .await
            .unwrap();
        let platform_role = services
            .role
            .create_platform(
                NewRole {
                    code: "security_http_platform".into(),
                    name: "Security HTTP Platform".into(),
                    description: None,
                },
                actor,
            )
            .await
            .unwrap();
        services
            .role
            .grant_permission_for_platform(platform_role.id, "platform:user:read", actor)
            .await
            .unwrap();
        services
            .role
            .assign_platform_user_role(user.id, platform_role.id, actor)
            .await
            .unwrap();

        let codec = super::super::token::JwtCodec::new(&SecretString::from(TEST_SECRET.to_owned()));
        let access = codec.issue_access(user.id, Some(tenant.id)).unwrap();
        let token = access.expose_secret();
        let security = Arc::new(Security::new(backend_for(&services)));
        let router = protect(
            PolicyRouter::new()
                .route(
                    "/platform-probe",
                    policy_route(
                        get(ok_handler),
                        security.clone(),
                        RoutePolicy::Platform,
                        "platform:user:read",
                    ),
                )
                .route(
                    "/tenant-probe",
                    policy_route(
                        get(ok_handler),
                        security.clone(),
                        RoutePolicy::Tenant,
                        "iam:member:read",
                    ),
                )
                .route(
                    "/tenant-platform-probe",
                    policy_route(
                        get(ok_handler),
                        security.clone(),
                        RoutePolicy::Tenant,
                        "platform:user:read",
                    ),
                )
                .route(
                    "/authenticated-named-probe",
                    policy_route(
                        get(ok_handler),
                        security.clone(),
                        RoutePolicy::Authenticated,
                        "platform:user:read",
                    ),
                )
                .route(
                    "/authenticated-probe",
                    policy_route(
                        get(ok_handler),
                        security.clone(),
                        RoutePolicy::Authenticated,
                        "",
                    ),
                ),
            HttpOptions::default(),
        )
        .unwrap();
        let request = |path: &str| {
            let builder = Request::builder()
                .uri(path)
                .header(header::AUTHORIZATION, format!("Bearer {token}"));
            builder.body(Body::empty()).unwrap()
        };

        let allowed = router
            .clone()
            .oneshot(request("/platform-probe"))
            .await
            .unwrap();
        assert_eq!(allowed.status(), StatusCode::OK);
        let denied = router
            .clone()
            .oneshot(request("/tenant-probe"))
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);
        assert_eq!(response_problem_code(denied).await, "TENANT.ACCESS_DENIED");
        let allowed = router
            .clone()
            .oneshot(request("/authenticated-probe"))
            .await
            .unwrap();
        assert_eq!(allowed.status(), StatusCode::OK);
        let denied = router
            .clone()
            .oneshot(request("/authenticated-named-probe"))
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);
        assert_eq!(
            response_problem_code(denied).await,
            "AUTH.PERMISSION_DENIED"
        );

        let member = services
            .member_commands
            .add_for_platform(tenant.id, NewMember { user_id: user.id }, actor)
            .await
            .unwrap();
        let context = security
            .establish(RoutePolicy::Tenant, Some(token))
            .await
            .unwrap()
            .unwrap()
            .tenant()
            .unwrap()
            .clone();
        for path in ["/tenant-probe", "/tenant-platform-probe"] {
            let denied = router.clone().oneshot(request(path)).await.unwrap();
            assert_eq!(denied.status(), StatusCode::FORBIDDEN);
            assert_eq!(
                response_problem_code(denied).await,
                "AUTH.PERMISSION_DENIED"
            );
        }

        let tenant_role = services
            .role
            .create_for_tenant(
                &context,
                NewRole {
                    code: "security_http_tenant".into(),
                    name: "Security HTTP Tenant".into(),
                    description: None,
                },
                RequestId::now_v7(),
            )
            .await
            .unwrap();
        services
            .role
            .grant_permission_for_tenant(
                &context,
                tenant_role.id,
                "iam:member:read",
                RequestId::now_v7(),
            )
            .await
            .unwrap();
        services
            .role
            .assign_member_role_for_tenant(&context, member.id, tenant_role.id, RequestId::now_v7())
            .await
            .unwrap();
        let allowed = router
            .clone()
            .oneshot(request("/tenant-probe"))
            .await
            .unwrap();
        assert_eq!(allowed.status(), StatusCode::OK);
        let denied = router
            .clone()
            .oneshot(request("/tenant-platform-probe"))
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);
        assert_eq!(
            response_problem_code(denied).await,
            "AUTH.PERMISSION_DENIED"
        );

        let loaded = services
            .role
            .get_for_tenant(&context, tenant_role.id)
            .await
            .unwrap();
        services
            .role
            .update_for_tenant(
                &context,
                tenant_role.id,
                RoleChanges {
                    name: None,
                    description: None,
                    status: Some(RoleStatus::Disabled),
                    version: loaded.version,
                },
                RequestId::now_v7(),
            )
            .await
            .unwrap();
        let denied = router
            .clone()
            .oneshot(request("/tenant-probe"))
            .await
            .unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);
        assert_eq!(
            response_problem_code(denied).await,
            "AUTH.PERMISSION_DENIED"
        );

        let loaded = services.role.get_platform(platform_role.id).await.unwrap();
        services
            .role
            .update_platform(
                platform_role.id,
                RoleChanges {
                    name: None,
                    description: None,
                    status: Some(RoleStatus::Disabled),
                    version: loaded.version,
                },
                actor,
            )
            .await
            .unwrap();
        let denied = router.oneshot(request("/platform-probe")).await.unwrap();
        assert_eq!(denied.status(), StatusCode::FORBIDDEN);
        assert_eq!(
            response_problem_code(denied).await,
            "AUTH.PERMISSION_DENIED"
        );
    }

    #[sqlx::test(migrator = "iam_database::MIGRATOR")]
    async fn platform_admin_without_tenant_scope_passes_platform_routes_and_is_denied_tenant_routes(
        pool: PgPool,
    ) {
        let (services, ids) = test_services(pool);
        services.catalog.sync().await.unwrap();
        let actor = AuditActor {
            request_id: RequestId::now_v7(),
            actor_id: ids.next_id().unwrap(),
        };
        let tenant = services
            .tenant
            .create(
                NewTenant {
                    code: "security.platform_admin".into(),
                    name: "Security Platform Admin".into(),
                },
                actor,
            )
            .await
            .unwrap();
        let admin = services
            .user
            .create(
                NewUser {
                    username: "security.platform_admin".into(),
                    email: "security.platform.admin@example.com".into(),
                    display_name: None,
                },
                actor,
            )
            .await
            .unwrap();
        let platform_role = services
            .role
            .create_platform(
                NewRole {
                    code: "security_platform_admin".into(),
                    name: "Security Platform Admin".into(),
                    description: None,
                },
                actor,
            )
            .await
            .unwrap();
        services
            .role
            .grant_permission_for_platform(platform_role.id, "platform:user:read", actor)
            .await
            .unwrap();
        services
            .role
            .assign_platform_user_role(admin.id, platform_role.id, actor)
            .await
            .unwrap();

        let codec = super::super::token::JwtCodec::new(&SecretString::from(TEST_SECRET.to_owned()));
        let unscoped = codec.issue_access(admin.id, None).unwrap();
        let unscoped_token = unscoped.expose_secret();
        let scoped = codec.issue_access(admin.id, Some(tenant.id)).unwrap();
        let scoped_token = scoped.expose_secret();
        let backend = backend_for(&services);
        let security = Arc::new(Security::new(backend.clone()));

        for token in [unscoped_token, scoped_token] {
            let principal = security
                .establish(RoutePolicy::Platform, Some(token))
                .await
                .unwrap()
                .unwrap();
            assert_eq!(principal.scope(), PrincipalScope::Platform);
            assert!(principal.tenant().is_none());
            security
                .verify(RoutePolicy::Platform, Some(token), "platform:user:read")
                .await
                .unwrap();
        }

        assert!(matches!(
            security
                .establish(RoutePolicy::Tenant, Some(unscoped_token))
                .await,
            Err(SecurityError::Unauthorized)
        ));
        assert!(matches!(
            security
                .establish(RoutePolicy::Tenant, Some(scoped_token))
                .await,
            Err(SecurityError::TenantDenied)
        ));
    }

    #[sqlx::test(migrator = "iam_database::MIGRATOR")]
    async fn tenant_scope_is_fixed_by_the_token_and_cannot_cross_tenants(pool: PgPool) {
        let (services, ids) = test_services(pool);
        services.catalog.sync().await.unwrap();
        let actor = AuditActor {
            request_id: RequestId::now_v7(),
            actor_id: ids.next_id().unwrap(),
        };
        let tenant_a = services
            .tenant
            .create(
                NewTenant {
                    code: "security.scope_a".into(),
                    name: "Security Scope A".into(),
                },
                actor,
            )
            .await
            .unwrap();
        let tenant_b = services
            .tenant
            .create(
                NewTenant {
                    code: "security.scope_b".into(),
                    name: "Security Scope B".into(),
                },
                actor,
            )
            .await
            .unwrap();
        let user = services
            .user
            .create(
                NewUser {
                    username: "security.scope".into(),
                    email: "security.scope@example.com".into(),
                    display_name: None,
                },
                actor,
            )
            .await
            .unwrap();
        let member = services
            .member_commands
            .add_for_platform(tenant_a.id, NewMember { user_id: user.id }, actor)
            .await
            .unwrap();

        let codec = super::super::token::JwtCodec::new(&SecretString::from(TEST_SECRET.to_owned()));
        let access = codec.issue_access(user.id, Some(tenant_a.id)).unwrap();
        let token = access.expose_secret();
        let security = Security::new(backend_for(&services));

        let principal = security
            .establish(RoutePolicy::Tenant, Some(token))
            .await
            .unwrap()
            .unwrap();
        let context = principal.tenant().unwrap().clone();
        assert_eq!(context.tenant_id(), tenant_a.id);
        assert_eq!(context.member_id(), member.id);

        let other = codec.issue_access(user.id, Some(tenant_b.id)).unwrap();
        assert!(matches!(
            security
                .establish(RoutePolicy::Tenant, Some(other.expose_secret()))
                .await,
            Err(SecurityError::TenantDenied)
        ));
    }
}
