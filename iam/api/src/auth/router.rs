use super::handler;
use crate::AppState;
use axum::routing::post;
use iam_http::{PolicyRouter, policy_route};
use iam_http::{RoutePolicy, Security, SecurityBackend};
use std::sync::Arc;

pub(crate) fn routes<B: SecurityBackend>(
    router: PolicyRouter,
    state: AppState,
    security: Arc<Security<B>>,
) -> PolicyRouter {
    router
        .route(
            "/api/v1/auth/login",
            policy_route(
                post(handler::login).with_state(state.clone()),
                security.clone(),
                RoutePolicy::Public,
                "",
            ),
        )
        .route(
            "/api/v1/auth/refresh",
            policy_route(
                post(handler::refresh).with_state(state.clone()),
                security.clone(),
                RoutePolicy::Public,
                "",
            ),
        )
        .route(
            "/api/v1/auth/switch-tenant",
            policy_route(
                post(handler::switch_tenant).with_state(state),
                security,
                RoutePolicy::Authenticated,
                "",
            ),
        )
}
