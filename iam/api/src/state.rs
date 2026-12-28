use iam_core::SnowflakeGenerator;
use iam_database::PgPool;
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
    pub ids: Arc<SnowflakeGenerator>,
    ready: AtomicBool,
}
impl Services {
    pub fn new(pool: PgPool, ids: Arc<SnowflakeGenerator>) -> Self {
        let audit = crate::AuditService::new(pool.clone());
        let user = crate::UserService::new(pool.clone(), ids.clone(), audit.clone());
        let credential =
            crate::CredentialService::new(pool.clone(), ids.clone(), audit.clone(), user.clone());
        Self {
            audit,
            user,
            credential,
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
