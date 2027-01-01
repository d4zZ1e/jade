//! Private permission module. Export only required application services.
mod model;
mod service;

pub use service::AuthorizationService;
pub use service::OwnershipRule;
pub(crate) use service::{platform_permission_codes, tenant_permission_codes};
