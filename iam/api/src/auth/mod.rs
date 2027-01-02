//! Private auth module. Export only required application services.

pub(crate) mod domain;
mod http;
mod infrastructure;
pub(crate) mod service;

pub(crate) use domain::error;
pub use domain::error::AuthError;
pub(crate) use http::router::routes;
pub(crate) use http::security::JwtSecurityBackend;
pub(crate) use infrastructure::{limiter, token};
pub(crate) use service::AuthService;
