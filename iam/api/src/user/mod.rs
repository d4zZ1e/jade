//! Private user module. Export only required application services.

mod domain;
mod http;
mod infrastructure;
mod service;

pub use domain::error::UserError;
pub use domain::{NewUser, User, UserChanges, UserFilter, UserStatus};
pub use service::UserService;

#[cfg(test)]
pub(crate) use http::router::ROUTE_PERMISSIONS;
pub(crate) use http::router::routes;
pub(crate) use infrastructure::tx;
