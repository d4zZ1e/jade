use super::handler;
use crate::AppState;
use axum::routing::get;
use iam_core::{RoutePolicy, Security, SecurityBackend};
use iam_http::{PolicyRouter, policy_route};
use std::sync::Arc;

pub(crate) const TENANT_PERMISSIONS_READ_PERMISSION: &str = "iam:permission:read";
pub(crate) const PLATFORM_RESOURCES_READ_PERMISSION: &str = "platform:resource:read";
pub(crate) const PLATFORM_PERMISSIONS_READ_PERMISSION: &str = "platform:permission:read";

#[cfg(test)]
pub(crate) const ROUTE_PERMISSIONS: &[(&str, RoutePolicy)] = &[
    (TENANT_PERMISSIONS_READ_PERMISSION, RoutePolicy::Tenant),
    (PLATFORM_RESOURCES_READ_PERMISSION, RoutePolicy::Platform),
    (PLATFORM_PERMISSIONS_READ_PERMISSION, RoutePolicy::Platform),
];

pub(crate) fn routes<B: SecurityBackend>(
    router: PolicyRouter,
    state: AppState,
    security: Arc<Security<B>>,
) -> PolicyRouter {
    router
        .route(
            "/api/v1/tenant/permissions",
            policy_route(
                get(handler::list_tenant_permissions).with_state(state.clone()),
                security.clone(),
                RoutePolicy::Tenant,
                TENANT_PERMISSIONS_READ_PERMISSION,
            ),
        )
        .route(
            "/api/v1/platform/resources",
            policy_route(
                get(handler::list_platform_resources).with_state(state.clone()),
                security.clone(),
                RoutePolicy::Platform,
                PLATFORM_RESOURCES_READ_PERMISSION,
            ),
        )
        .route(
            "/api/v1/platform/permissions",
            policy_route(
                get(handler::list_platform_permissions).with_state(state),
                security,
                RoutePolicy::Platform,
                PLATFORM_PERMISSIONS_READ_PERMISSION,
            ),
        )
}
