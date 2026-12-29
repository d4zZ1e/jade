use iam_database::PgPool;
use iam_http::SnowflakeGenerator;
use secrecy::SecretString;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
#[derive(Clone)]
pub struct AppState {
    pub services: Arc<Services>,
}
pub struct Services {
    pub pool: PgPool,
    pub audit: crate::AuditService,
    pub user: crate::UserService,
    pub credential: crate::CredentialService,
    pub tenant: crate::TenantService,
    pub member: crate::MemberService,
    pub catalog: crate::CatalogService,
    pub role: crate::RoleService,
    pub authorization: crate::AuthorizationService,
    pub ids: Arc<SnowflakeGenerator>,
    pub(crate) auth: crate::auth::AuthService,
    ready: AtomicBool,
}
impl Services {
    pub fn new(
        pool: PgPool,
        ids: Arc<SnowflakeGenerator>,
        jwt_secret: SecretString,
        rate_limit_capacity: usize,
    ) -> Self {
        let audit = crate::AuditService::new(pool.clone());
        let user = crate::UserService::new(pool.clone(), ids.clone(), audit.clone());
        let credential =
            crate::CredentialService::new(pool.clone(), ids.clone(), audit.clone(), user.clone());
        let tenant = crate::TenantService::new(pool.clone(), ids.clone(), audit.clone());
        let member = crate::MemberService::new(
            pool.clone(),
            ids.clone(),
            audit.clone(),
            tenant.clone(),
            user.clone(),
        );
        let catalog = crate::CatalogService::new(pool.clone(), ids.clone(), audit.clone());
        let role = crate::RoleService::new(
            pool.clone(),
            ids.clone(),
            audit.clone(),
            catalog.clone(),
            tenant.clone(),
            member.clone(),
            user.clone(),
        );
        let authorization =
            crate::AuthorizationService::new(pool.clone(), role.clone(), catalog.clone());
        let auth = crate::auth::AuthService::new(
            jwt_secret,
            rate_limit_capacity,
            user.clone(),
            credential.clone(),
            member.clone(),
        );
        Self {
            audit,
            user,
            credential,
            tenant,
            member,
            catalog,
            role,
            authorization,
            auth,
            pool,
            ids,
            ready: AtomicBool::new(false),
        }
    }
    pub fn set_ready(&self, ready: bool) {
        self.ready.store(ready, Ordering::Release)
    }
    pub fn is_ready(&self) -> bool {
        self.ready.load(Ordering::Acquire) && self.ids.is_available()
    }
}
