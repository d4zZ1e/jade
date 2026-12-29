use crate::{RequestId, SnowflakeId};
use std::{future::Future, net::IpAddr, time::Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoutePolicy {
    Public,
    Authenticated,
    Platform,
    Tenant,
    Internal,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SecurityError {
    #[error("authentication required")]
    Unauthorized,
    #[error("permission denied")]
    Forbidden,
    #[error("tenant access denied")]
    TenantDenied,
}
/// Untrusted evidence returned only by a startup-registered verification backend.
pub struct IdentityEvidence {
    pub user_id: SnowflakeId,
    pub session_id: Option<SnowflakeId>,
    pub internal: bool,
}
#[derive(Clone, Debug)]
pub struct Identity {
    user_id: SnowflakeId,
    session_id: Option<SnowflakeId>,
    internal: bool,
}
impl Identity {
    pub fn user_id(&self) -> SnowflakeId {
        self.user_id
    }
    pub fn session_id(&self) -> Option<SnowflakeId> {
        self.session_id
    }
}
/// Constructed only after identity and membership verification.
/// ```compile_fail
/// let _: iam_core::TenantContext = serde_json::from_str("{}").unwrap();
/// ```
/// ```compile_fail
/// use iam_core::{TenantContext, SnowflakeId};
/// let context = TenantContext { tenant_id: "1".parse::<SnowflakeId>().unwrap() };
/// ```
#[derive(Clone, Debug)]
pub struct TenantContext {
    tenant_id: SnowflakeId,
    member_id: SnowflakeId,
    identity: Identity,
}
impl TenantContext {
    pub fn tenant_id(&self) -> SnowflakeId {
        self.tenant_id
    }
    pub fn member_id(&self) -> SnowflakeId {
        self.member_id
    }
    pub fn identity(&self) -> &Identity {
        &self.identity
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrincipalScope {
    Authenticated,
    Platform,
    Tenant,
    Internal,
}
#[derive(Clone, Debug)]
pub struct Principal {
    identity: Identity,
    scope: PrincipalScope,
    tenant: Option<TenantContext>,
}
impl Principal {
    pub fn identity(&self) -> &Identity {
        &self.identity
    }
    pub fn scope(&self) -> PrincipalScope {
        self.scope
    }
    pub fn tenant(&self) -> Option<&TenantContext> {
        self.tenant.as_ref()
    }
}
#[derive(Clone)]
pub struct RequestContext {
    pub request_id: RequestId,
    pub trace_id: Option<String>,
    pub principal: Option<Principal>,
    pub client_ip: IpAddr,
    pub started_at: Instant,
}
/// Backend installation belongs to the trusted startup composition boundary.
/// Ordinary handlers receive verified contexts, never backend registration rights.
pub trait SecurityBackend: Send + Sync + 'static {
    fn authenticate(
        &self,
        bearer: Option<&str>,
    ) -> impl Future<Output = Result<IdentityEvidence, SecurityError>> + Send;
    fn validate_user(
        &self,
        user_id: SnowflakeId,
    ) -> impl Future<Output = Result<(), SecurityError>> + Send;
    fn platform_access(
        &self,
        user_id: SnowflakeId,
    ) -> impl Future<Output = Result<(), SecurityError>> + Send;
    fn membership(
        &self,
        user: SnowflakeId,
        tenant: SnowflakeId,
    ) -> impl Future<Output = Result<SnowflakeId, SecurityError>> + Send;
    fn authorize(
        &self,
        principal: &Principal,
        permission: &str,
    ) -> impl Future<Output = Result<(), SecurityError>> + Send;
}
pub struct Security<B> {
    backend: B,
}
impl<B: SecurityBackend> Security<B> {
    pub fn new(backend: B) -> Self {
        Self { backend }
    }
    pub async fn authenticate(&self, bearer: Option<&str>) -> Result<Identity, SecurityError> {
        let evidence = self.backend.authenticate(bearer).await?;
        Ok(Identity {
            user_id: evidence.user_id,
            session_id: evidence.session_id,
            internal: evidence.internal,
        })
    }
    pub async fn establish(
        &self,
        policy: RoutePolicy,
        bearer: Option<&str>,
        tenant: Option<SnowflakeId>,
    ) -> Result<Option<Principal>, SecurityError> {
        if policy == RoutePolicy::Public {
            return Ok(None);
        }
        let identity = self.authenticate(bearer).await?;
        self.validate_user(policy, &identity).await?;
        self.establish_verified(policy, identity, tenant).await
    }
    pub async fn validate_user(
        &self,
        policy: RoutePolicy,
        identity: &Identity,
    ) -> Result<(), SecurityError> {
        if policy == RoutePolicy::Public {
            return Ok(());
        }
        self.backend
            .validate_user(identity.user_id)
            .await
            .map_err(|error| {
                if policy == RoutePolicy::Tenant {
                    SecurityError::TenantDenied
                } else {
                    error
                }
            })
    }
    pub async fn establish_verified(
        &self,
        policy: RoutePolicy,
        identity: Identity,
        tenant: Option<SnowflakeId>,
    ) -> Result<Option<Principal>, SecurityError> {
        let (scope, tenant) = match policy {
            RoutePolicy::Public => return Ok(None),
            RoutePolicy::Authenticated => (PrincipalScope::Authenticated, None),
            RoutePolicy::Platform => {
                self.backend.platform_access(identity.user_id()).await?;
                (PrincipalScope::Platform, None)
            }
            RoutePolicy::Internal if identity.internal => (PrincipalScope::Internal, None),
            RoutePolicy::Tenant => {
                let tenant_id = tenant.ok_or(SecurityError::TenantDenied)?;
                let member_id = self.backend.membership(identity.user_id, tenant_id).await?;
                (
                    PrincipalScope::Tenant,
                    Some(TenantContext {
                        tenant_id,
                        member_id,
                        identity: identity.clone(),
                    }),
                )
            }
            _ => return Err(SecurityError::Forbidden),
        };
        let principal = Principal {
            identity,
            scope,
            tenant,
        };
        Ok(Some(principal))
    }
    pub async fn authorize(
        &self,
        principal: &Principal,
        permission: &str,
    ) -> Result<(), SecurityError> {
        self.backend.authorize(principal, permission).await
    }
    pub async fn verify(
        &self,
        policy: RoutePolicy,
        bearer: Option<&str>,
        tenant: Option<SnowflakeId>,
        permission: &str,
    ) -> Result<Option<Principal>, SecurityError> {
        let principal = self.establish(policy, bearer, tenant).await?;
        if let Some(principal) = &principal {
            self.authorize(principal, permission).await?;
        }
        Ok(principal)
    }
}
pub struct DenyAll;
impl SecurityBackend for DenyAll {
    async fn authenticate(&self, _: Option<&str>) -> Result<IdentityEvidence, SecurityError> {
        Err(SecurityError::Unauthorized)
    }
    async fn validate_user(&self, _: SnowflakeId) -> Result<(), SecurityError> {
        Err(SecurityError::Forbidden)
    }
    async fn platform_access(&self, _: SnowflakeId) -> Result<(), SecurityError> {
        Err(SecurityError::Forbidden)
    }
    async fn membership(
        &self,
        _: SnowflakeId,
        _: SnowflakeId,
    ) -> Result<SnowflakeId, SecurityError> {
        Err(SecurityError::TenantDenied)
    }
    async fn authorize(&self, _: &Principal, _: &str) -> Result<(), SecurityError> {
        Err(SecurityError::Forbidden)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    struct Member;
    impl SecurityBackend for Member {
        async fn authenticate(
            &self,
            token: Option<&str>,
        ) -> Result<IdentityEvidence, SecurityError> {
            if token != Some("verified") {
                return Err(SecurityError::Unauthorized);
            }
            Ok(IdentityEvidence {
                user_id: "1".parse().unwrap(),
                session_id: None,
                internal: false,
            })
        }
        async fn validate_user(&self, _: SnowflakeId) -> Result<(), SecurityError> {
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
            if tenant.get() != 2 {
                return Err(SecurityError::TenantDenied);
            }
            Ok("3".parse().unwrap())
        }
        async fn authorize(&self, _: &Principal, _: &str) -> Result<(), SecurityError> {
            Ok(())
        }
    }
    #[tokio::test]
    async fn deny_and_membership_boundary() {
        let deny = Security::new(DenyAll);
        for policy in [
            RoutePolicy::Authenticated,
            RoutePolicy::Platform,
            RoutePolicy::Tenant,
            RoutePolicy::Internal,
        ] {
            assert!(
                deny.verify(policy, Some("forged"), Some("2".parse().unwrap()), "")
                    .await
                    .is_err()
            );
        }
        assert!(
            deny.verify(RoutePolicy::Public, None, None, "")
                .await
                .unwrap()
                .is_none()
        );
        let verifier = Security::new(Member);
        assert!(
            verifier
                .verify(
                    RoutePolicy::Tenant,
                    Some("verified"),
                    Some("4".parse().unwrap()),
                    ""
                )
                .await
                .is_err()
        );
        assert!(
            verifier
                .verify(RoutePolicy::Platform, Some("verified"), None, "")
                .await
                .is_err()
        );
        assert!(
            verifier
                .verify(RoutePolicy::Internal, Some("verified"), None, "")
                .await
                .is_err()
        );
        let p = verifier
            .verify(
                RoutePolicy::Tenant,
                Some("verified"),
                Some("2".parse().unwrap()),
                "",
            )
            .await
            .unwrap()
            .unwrap();
        assert_eq!(p.scope(), PrincipalScope::Tenant);
        assert_eq!(p.tenant().unwrap().tenant_id().get(), 2);
    }

    struct Recording {
        events: Arc<Mutex<Vec<&'static str>>>,
        user_ok: bool,
    }
    impl SecurityBackend for Recording {
        async fn authenticate(
            &self,
            token: Option<&str>,
        ) -> Result<IdentityEvidence, SecurityError> {
            self.events.lock().unwrap().push("authenticate");
            if token != Some("verified") {
                return Err(SecurityError::Unauthorized);
            }
            Ok(IdentityEvidence {
                user_id: "1".parse().unwrap(),
                session_id: None,
                internal: false,
            })
        }
        async fn validate_user(&self, _: SnowflakeId) -> Result<(), SecurityError> {
            self.events.lock().unwrap().push("validate_user");
            if self.user_ok {
                Ok(())
            } else {
                Err(SecurityError::Forbidden)
            }
        }
        async fn platform_access(&self, _: SnowflakeId) -> Result<(), SecurityError> {
            self.events.lock().unwrap().push("platform_access");
            if self.user_ok {
                Ok(())
            } else {
                Err(SecurityError::Forbidden)
            }
        }
        async fn membership(
            &self,
            _: SnowflakeId,
            _: SnowflakeId,
        ) -> Result<SnowflakeId, SecurityError> {
            self.events.lock().unwrap().push("membership");
            Ok("3".parse().unwrap())
        }
        async fn authorize(&self, _: &Principal, _: &str) -> Result<(), SecurityError> {
            self.events.lock().unwrap().push("authorize");
            Ok(())
        }
    }

    #[tokio::test]
    async fn user_gate_precedes_membership_and_maps_errors() {
        for policy in [
            RoutePolicy::Authenticated,
            RoutePolicy::Platform,
            RoutePolicy::Tenant,
            RoutePolicy::Internal,
        ] {
            let events = Arc::new(Mutex::new(Vec::new()));
            let security = Security::new(Recording {
                events: events.clone(),
                user_ok: false,
            });
            let error = security
                .verify(policy, Some("verified"), Some("2".parse().unwrap()), "")
                .await
                .unwrap_err();
            let expected = if policy == RoutePolicy::Tenant {
                SecurityError::TenantDenied
            } else {
                SecurityError::Forbidden
            };
            assert_eq!(error, expected);
            assert_eq!(
                *events.lock().unwrap(),
                vec!["authenticate", "validate_user"]
            );
        }

        let events = Arc::new(Mutex::new(Vec::new()));
        let security = Security::new(Recording {
            events: events.clone(),
            user_ok: true,
        });
        let principal = security
            .establish(
                RoutePolicy::Tenant,
                Some("verified"),
                Some("2".parse().unwrap()),
            )
            .await
            .unwrap()
            .unwrap();
        assert_eq!(principal.scope(), PrincipalScope::Tenant);
        assert_eq!(
            *events.lock().unwrap(),
            vec!["authenticate", "validate_user", "membership"]
        );

        let events = Arc::new(Mutex::new(Vec::new()));
        let security = Security::new(Recording {
            events: events.clone(),
            user_ok: true,
        });
        let platform = security
            .establish(RoutePolicy::Platform, Some("verified"), None)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(platform.scope(), PrincipalScope::Platform);
        assert!(platform.tenant().is_none());
        assert_eq!(
            *events.lock().unwrap(),
            vec!["authenticate", "validate_user", "platform_access"]
        );

        let events = Arc::new(Mutex::new(Vec::new()));
        let security = Security::new(Recording {
            events: events.clone(),
            user_ok: false,
        });
        assert!(matches!(
            security
                .establish(RoutePolicy::Platform, Some("verified"), None)
                .await,
            Err(SecurityError::Forbidden)
        ));
        assert_eq!(
            *events.lock().unwrap(),
            vec!["authenticate", "validate_user"]
        );

        let events = Arc::new(Mutex::new(Vec::new()));
        let security = Security::new(Recording {
            events: events.clone(),
            user_ok: false,
        });
        assert!(
            security
                .verify(
                    RoutePolicy::Public,
                    Some("verified"),
                    Some("2".parse().unwrap()),
                    "",
                )
                .await
                .unwrap()
                .is_none()
        );
        assert!(events.lock().unwrap().is_empty());
    }
}
