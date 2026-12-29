use crate::id::SnowflakeId;

/// Untrusted evidence returned only by a startup-registered verification backend.
pub struct IdentityEvidence {
    pub user_id: SnowflakeId,
    pub tenant_id: Option<SnowflakeId>,
    pub internal: bool,
}
#[derive(Clone, Debug)]
pub struct Identity {
    pub(super) user_id: SnowflakeId,
    pub(super) tenant_id: Option<SnowflakeId>,
    pub(super) internal: bool,
}
impl Identity {
    pub fn user_id(&self) -> SnowflakeId {
        self.user_id
    }
    pub fn tenant_id(&self) -> Option<SnowflakeId> {
        self.tenant_id
    }
}
/// Constructed only after identity and membership verification.
/// ```compile_fail
/// let _: iam_http::TenantContext = serde_json::from_str("{}").unwrap();
/// ```
/// ```compile_fail
/// use iam_http::{TenantContext, SnowflakeId};
/// let context = TenantContext { tenant_id: "1".parse::<SnowflakeId>().unwrap() };
/// ```
#[derive(Clone, Debug)]
pub struct TenantContext {
    pub(super) tenant_id: SnowflakeId,
    pub(super) member_id: SnowflakeId,
    pub(super) identity: Identity,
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
    pub(super) identity: Identity,
    pub(super) scope: PrincipalScope,
    pub(super) tenant: Option<TenantContext>,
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
