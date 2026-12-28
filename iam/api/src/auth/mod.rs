//! Private auth module. Export only required application services.

mod domain;
mod dto;
mod error;
mod handler;
mod limiter;
mod router;
mod security;
mod service;
mod token;

pub use error::AuthError;
pub(crate) use router::routes;
pub(crate) use security::JwtSecurityBackend;
pub(crate) use service::AuthService;
