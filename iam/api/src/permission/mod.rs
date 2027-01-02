//! Private permission module. Export only required application services.
mod domain;
mod infrastructure;
mod service;

pub use domain::OwnershipRule;
pub(crate) use infrastructure::repository::{platform_permission_codes, tenant_permission_codes};
pub use service::AuthorizationService;
