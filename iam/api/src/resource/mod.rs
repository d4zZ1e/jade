//! Private resource module. Export only required application services.
mod domain;
mod http;
mod infrastructure;
mod service;

pub use domain::error::ResourceError;
pub use domain::{
    Permission, PermissionFilter, PermissionStatus, Resource, ResourceFilter, ResourceScope,
    ResourceStatus,
};
pub use service::CatalogService;

#[cfg(test)]
pub(crate) use domain::catalog::PERMISSION_DEFINITIONS;
pub(crate) use domain::validate_permission_code;
#[cfg(test)]
pub(crate) use http::router::ROUTE_PERMISSIONS;
pub(crate) use http::router::{
    PLATFORM_PERMISSIONS_READ_PERMISSION, TENANT_PERMISSIONS_READ_PERMISSION, routes,
};
pub(crate) use infrastructure::tx;
