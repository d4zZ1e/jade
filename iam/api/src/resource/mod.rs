//! Private resource module. Export only required application services.
mod catalog;
mod domain;
mod dto;
mod error;
mod handler;
mod repository;
mod router;
mod service;
pub(crate) mod tx;

pub use domain::{
    Permission, PermissionFilter, PermissionStatus, Resource, ResourceFilter, ResourceScope,
    ResourceStatus,
};
pub use error::ResourceError;
pub use service::CatalogService;

#[cfg(test)]
pub(crate) use catalog::PERMISSION_DEFINITIONS;
pub(crate) use domain::validate_permission_code;
#[cfg(test)]
pub(crate) use router::ROUTE_PERMISSIONS;
pub(crate) use router::{
    PLATFORM_PERMISSIONS_READ_PERMISSION, TENANT_PERMISSIONS_READ_PERMISSION, routes,
};
