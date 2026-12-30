//! Private credential module. Export only required application services.

mod domain;
mod dto;
mod error;
mod handler;
mod repository;
mod router;
mod service;
pub(crate) mod tx;

pub(crate) use domain::validate_password;
pub use domain::{CredentialMetadata, CredentialType, PASSWORD_MAX_BYTES, PASSWORD_MIN_BYTES};
pub use error::CredentialError;
pub use service::CredentialService;

#[cfg(test)]
pub(crate) use router::ROUTE_PERMISSIONS;
pub(crate) use router::routes;
