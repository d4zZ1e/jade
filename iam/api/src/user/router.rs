use super::handler;
use crate::AppState;
use axum::routing::{get, patch, post};
use iam_core::{RoutePolicy, Security, SecurityBackend};
use iam_http::{PolicyRouter, policy_route};
use std::sync::Arc;

pub(super) const USERS_READ_PERMISSION: &str = "platform:user:read";
pub(super) const USERS_CREATE_PERMISSION: &str = "platform:user:create";
pub(super) const USERS_UPDATE_PERMISSION: &str = "platform:user:update";

#[cfg(test)]
pub(crate) const ROUTE_PERMISSIONS: &[(&str, RoutePolicy)] = &[
    (USERS_READ_PERMISSION, RoutePolicy::Platform),
    (USERS_CREATE_PERMISSION, RoutePolicy::Platform),
    (USERS_UPDATE_PERMISSION, RoutePolicy::Platform),
];

pub(crate) fn routes<B: SecurityBackend>(
    router: PolicyRouter,
    state: AppState,
    security: Arc<Security<B>>,
) -> PolicyRouter {
    router
        .route(
            "/api/v1/users",
            policy_route(
                get(handler::list).with_state(state.clone()),
                security.clone(),
                RoutePolicy::Platform,
                USERS_READ_PERMISSION,
            ),
        )
        .route(
            "/api/v1/users",
            policy_route(
                post(handler::create).with_state(state.clone()),
                security.clone(),
                RoutePolicy::Platform,
                USERS_CREATE_PERMISSION,
            ),
        )
        .route(
            "/api/v1/users/{user_id}",
            policy_route(
                get(handler::get).with_state(state.clone()),
                security.clone(),
                RoutePolicy::Platform,
                USERS_READ_PERMISSION,
            ),
        )
        .route(
            "/api/v1/users/{user_id}",
            policy_route(
                patch(handler::update).with_state(state),
                security,
                RoutePolicy::Platform,
                USERS_UPDATE_PERMISSION,
            ),
        )
}
