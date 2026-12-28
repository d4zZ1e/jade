use super::service::AuthService;
use iam_core::{
    IdentityEvidence, Principal, PrincipalScope, SecurityBackend, SecurityError, SnowflakeId,
};

#[derive(Clone)]
pub(crate) struct JwtSecurityBackend {
    auth: AuthService,
}

impl JwtSecurityBackend {
    pub(crate) fn new(auth: AuthService) -> Self {
        Self { auth }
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

    async fn membership(
        &self,
        _: SnowflakeId,
        _: SnowflakeId,
    ) -> Result<SnowflakeId, SecurityError> {
        Err(SecurityError::TenantDenied)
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
    use crate::Services;
    use axum::{
        body::Body,
        http::{Request, StatusCode, header},
        routing::get,
    };
    use iam_core::{RoutePolicy, Security, SnowflakeGenerator};
    use iam_database::PgPoolOptions;
    use iam_http::{HttpOptions, PolicyRouter, policy_route, protect};
    use secrecy::{ExposeSecret, SecretString};
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };
    use tower::ServiceExt;

    const TEST_SECRET: &str = "security-t2v8-u2m6c9-l27ndwl1-zuxc62j7eqv2m7p6vcn85r4u9f";

    fn backend() -> JwtSecurityBackend {
        let pool = PgPoolOptions::new()
            .connect_lazy("postgres://unused@127.0.0.1:1/offline")
            .unwrap();
        let ids = Arc::new(SnowflakeGenerator::new(61).unwrap());
        let services = Services::new(pool, ids, SecretString::from(TEST_SECRET.to_owned()), 100);
        JwtSecurityBackend::new(services.auth.clone())
    }

    #[tokio::test]
    async fn authenticates_only_access_tokens_as_ordinary_users() {
        let codec = super::super::token::JwtCodec::new(&SecretString::from(TEST_SECRET.to_owned()));
        let user_id: SnowflakeId = "9007199254740993".parse().unwrap();
        let pair = codec.issue_pair(user_id).unwrap();
        let access = pair.access_secret().expose_secret();
        let refresh = pair.refresh_secret().expose_secret();
        let security = Security::new(backend());

        let principal = security
            .verify(RoutePolicy::Authenticated, Some(access), None, "")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(principal.identity().user_id(), user_id);
        assert_eq!(principal.scope(), PrincipalScope::Authenticated);

        assert!(matches!(
            security
                .verify(RoutePolicy::Authenticated, None, None, "")
                .await,
            Err(SecurityError::Unauthorized)
        ));
        assert!(matches!(
            security
                .verify(RoutePolicy::Authenticated, Some(refresh), None, "",)
                .await,
            Err(SecurityError::Unauthorized)
        ));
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
        for policy in [
            RoutePolicy::Platform,
            RoutePolicy::Tenant,
            RoutePolicy::Internal,
        ] {
            assert!(
                security
                    .verify(policy, Some(access), None, "")
                    .await
                    .is_err()
            );
        }
    }

    #[tokio::test]
    async fn invalid_authentication_precedes_limit_and_authorization() {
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

        let codec = super::super::token::JwtCodec::new(&SecretString::from(TEST_SECRET.to_owned()));
        let access = codec
            .issue_access("9007199254740993".parse().unwrap())
            .unwrap();
        let authorize_calls = Arc::new(AtomicUsize::new(0));
        let security = Arc::new(Security::new(Counting {
            inner: backend(),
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
}
