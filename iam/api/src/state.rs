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
    pub ids: Arc<SnowflakeGenerator>,
    ready: AtomicBool,
}
impl Services {
    pub fn new(pool: PgPool, ids: Arc<SnowflakeGenerator>) -> Self {
        Self {
            audit: crate::AuditService::new(pool.clone()),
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
