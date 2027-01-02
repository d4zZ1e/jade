//! Private tenant module. Export only required application services.

mod domain;
mod http;
mod infrastructure;
mod service;

pub use domain::error::TenantError;
pub use domain::{NewTenant, Tenant, TenantChanges, TenantFilter, TenantStatus};
pub use service::TenantService;

#[cfg(test)]
pub(crate) use http::router::ROUTE_PERMISSIONS;
pub(crate) use http::router::routes;
pub(crate) use infrastructure::tx;
