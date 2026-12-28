use super::handler;
use crate::AppState;
use axum::routing::{get, patch, post};
use iam_core::{RoutePolicy, Security, SecurityBackend};
use iam_http::{PolicyRouter, policy_route};
use std::sync::Arc;

pub(super) const TENANTS_READ_PERMISSION: &str = "platform.tenants.read";
pub(super) const TENANTS_WRITE_PERMISSION: &str = "platform.tenants.write";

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
                TENANTS_WRITE_PERMISSION,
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
                TENANTS_WRITE_PERMISSION,
            ),
        )
}
