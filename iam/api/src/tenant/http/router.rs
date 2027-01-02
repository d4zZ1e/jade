use super::handler;
use crate::AppState;
use axum::routing::{get, patch, post};
use iam_http::{PolicyRouter, policy_route};
use iam_http::{RoutePolicy, Security, SecurityBackend};
use std::sync::Arc;

pub(super) const TENANTS_READ_PERMISSION: &str = "platform:tenant:read";
pub(super) const TENANTS_CREATE_PERMISSION: &str = "platform:tenant:create";
pub(super) const TENANTS_UPDATE_PERMISSION: &str = "platform:tenant:update";

#[cfg(test)]
pub(crate) const ROUTE_PERMISSIONS: &[(&str, RoutePolicy)] = &[
    (TENANTS_READ_PERMISSION, RoutePolicy::Platform),
    (TENANTS_CREATE_PERMISSION, RoutePolicy::Platform),
    (TENANTS_UPDATE_PERMISSION, RoutePolicy::Platform),
];

pub(crate) fn routes<B: SecurityBackend>(
    router: PolicyRouter,
    state: AppState,
    security: Arc<Security<B>>,
) -> PolicyRouter {
    router
        .route(
            "/api/v1/tenants",
            policy_route(
                get(handler::list).with_state(state.clone()),
                security.clone(),
                RoutePolicy::Platform,
                TENANTS_READ_PERMISSION,
            ),
        )
        .route(
            "/api/v1/tenants",
            policy_route(
                post(handler::create).with_state(state.clone()),
                security.clone(),
                RoutePolicy::Platform,
                TENANTS_CREATE_PERMISSION,
            ),
        )
        .route(
            "/api/v1/tenants/{tenant_id}",
            policy_route(
                get(handler::get).with_state(state.clone()),
                security.clone(),
                RoutePolicy::Platform,
                TENANTS_READ_PERMISSION,
            ),
        )
        .route(
            "/api/v1/tenants/{tenant_id}",
            policy_route(
                patch(handler::update).with_state(state),
                security,
                RoutePolicy::Platform,
                TENANTS_UPDATE_PERMISSION,
            ),
        )
}
