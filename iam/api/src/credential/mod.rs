//! Private credential module. Export only required application services.

mod domain;
mod http;
mod infrastructure;
mod service;

pub use domain::error::CredentialError;
pub(crate) use domain::validate_password;
pub use domain::{CredentialMetadata, CredentialType, PASSWORD_MAX_BYTES, PASSWORD_MIN_BYTES};
pub use service::{CredentialService, CredentialUseCases};

#[cfg(test)]
pub(crate) use http::router::ROUTE_PERMISSIONS;
pub(crate) use http::router::routes;
pub(crate) use infrastructure::tx;
