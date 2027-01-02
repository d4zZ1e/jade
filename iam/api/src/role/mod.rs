//! Private role module. Export only required application services.
pub(crate) mod domain;
mod http;
mod infrastructure;
mod service;

pub use domain::error::RoleError;
pub use domain::{NewRole, Role, RoleChanges, RoleFilter, RoleStatus};
pub use service::RoleService;

#[cfg(test)]
pub(crate) use http::router::ROUTE_PERMISSIONS;
pub(crate) use http::router::routes;
