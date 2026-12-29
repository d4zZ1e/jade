//! Private role module. Export only required application services.
mod domain;
mod dto;
mod error;
mod handler;
mod repository;
mod router;
mod service;
mod system;

pub use domain::{NewRole, Role, RoleChanges, RoleFilter, RolePermissionPolicy, RoleStatus};
pub use error::RoleError;
pub use service::RoleService;

pub(crate) use domain::tenant_domain;
#[cfg(test)]
pub(crate) use router::ROUTE_PERMISSIONS;
pub(crate) use router::routes;
