use super::handler;
use crate::AppState;
use axum::routing::{get, put};
use iam_http::{PolicyRouter, policy_route};
use iam_http::{RoutePolicy, Security, SecurityBackend};
use std::sync::Arc;

pub(super) const CREDENTIALS_READ_PERMISSION: &str = "platform:credential:read";
pub(super) const CREDENTIALS_WRITE_PERMISSION: &str = "platform:credential:write";

#[cfg(test)]
pub(crate) const ROUTE_PERMISSIONS: &[(&str, RoutePolicy)] = &[
    (CREDENTIALS_READ_PERMISSION, RoutePolicy::Platform),
    (CREDENTIALS_WRITE_PERMISSION, RoutePolicy::Platform),
];

pub(crate) fn routes<B: SecurityBackend>(
    router: PolicyRouter,
    state: AppState,
    security: Arc<Security<B>>,
) -> PolicyRouter {
    let path = "/api/v1/users/{user_id}/credentials/password";
    router
        .route(
            path,
            policy_route(
                get(handler::get).with_state(state.clone()),
                security.clone(),
                RoutePolicy::Platform,
                CREDENTIALS_READ_PERMISSION,
            ),
        )
        .route(
            path,
            policy_route(
                put(handler::put).delete(handler::delete).with_state(state),
                security,
                RoutePolicy::Platform,
                CREDENTIALS_WRITE_PERMISSION,
            ),
        )
}
