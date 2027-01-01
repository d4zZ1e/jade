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
    pub credential_commands: crate::CredentialUseCases,
    pub tenant: crate::TenantService,
    pub member: crate::MemberService,
    pub member_commands: crate::MemberUseCases,
    pub overview: crate::OverviewService,
    pub catalog: crate::CatalogService,
    pub role: crate::RoleService,
    pub authorization: crate::AuthorizationService,
    pub ids: Arc<SnowflakeGenerator>,
    pub(crate) auth: crate::application::authentication::AuthService,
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
        let credential = crate::CredentialService::new(pool.clone());
        let credential_commands =
            crate::CredentialUseCases::new(pool.clone(), ids.clone(), audit.clone());
        let tenant = crate::TenantService::new(pool.clone(), ids.clone(), audit.clone());
        let member = crate::MemberService::new(pool.clone());
        let member_commands = crate::MemberUseCases::new(pool.clone(), ids.clone(), audit.clone());
        let overview = crate::OverviewService::new(pool.clone());
        let catalog = crate::CatalogService::new(pool.clone(), ids.clone(), audit.clone());
        let role = crate::RoleService::new(pool.clone(), ids.clone(), audit.clone());
        let authorization = crate::AuthorizationService::new(pool.clone());
        let auth = crate::application::authentication::AuthService::new(
            jwt_secret,
            rate_limit_capacity,
            pool.clone(),
            credential.clone(),
        );
        Self {
            audit,
            user,
            credential,
            credential_commands,
            tenant,
            member,
            member_commands,
            overview,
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
