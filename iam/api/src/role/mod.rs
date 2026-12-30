//! Private role module. Export only required application services.
pub(crate) mod domain;
mod dto;
pub(crate) mod error;
mod handler;
mod repository;
mod router;
pub(crate) mod system;
pub(crate) mod tx;

pub use domain::{NewRole, Role, RoleChanges, RoleFilter, RoleStatus};
pub use error::RoleError;

#[cfg(test)]
pub(crate) use router::ROUTE_PERMISSIONS;
pub(crate) use router::routes;
