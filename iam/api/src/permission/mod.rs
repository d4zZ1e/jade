//! Private permission module. Export only required application services.
mod model;
mod service;

pub use service::AuthorizationService;
pub use service::OwnershipRule;
