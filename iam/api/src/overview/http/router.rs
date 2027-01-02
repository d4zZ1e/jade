use super::handler;
use crate::AppState;
use axum::routing::get;
use iam_http::{PolicyRouter, RoutePolicy, Security, SecurityBackend, policy_route};
use std::sync::Arc;

pub(super) const TENANT_OVERVIEW_READ_PERMISSION: &str = "iam:overview:read";

#[cfg(test)]
pub(crate) const ROUTE_PERMISSIONS: &[(&str, RoutePolicy)] =
    &[(TENANT_OVERVIEW_READ_PERMISSION, RoutePolicy::Tenant)];

pub(crate) fn routes<B: SecurityBackend>(
    router: PolicyRouter,
    state: AppState,
    security: Arc<Security<B>>,
) -> PolicyRouter {
    router.route(
        "/api/v1/tenant/overview",
        policy_route(
            get(handler::overview).with_state(state),
            security,
            RoutePolicy::Tenant,
            TENANT_OVERVIEW_READ_PERMISSION,
        ),
    )
}
