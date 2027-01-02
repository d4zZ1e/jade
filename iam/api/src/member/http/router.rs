use super::handler;
use crate::AppState;
use axum::routing::{get, patch, post};
use iam_http::{PolicyRouter, policy_route};
use iam_http::{RoutePolicy, Security, SecurityBackend};
use std::sync::Arc;

pub(super) const TENANT_MEMBERS_READ_PERMISSION: &str = "iam:member:read";
pub(super) const TENANT_MEMBERS_WRITE_PERMISSION: &str = "iam:member:write";

#[cfg(test)]
pub(crate) const ROUTE_PERMISSIONS: &[(&str, RoutePolicy)] = &[
    (TENANT_MEMBERS_READ_PERMISSION, RoutePolicy::Tenant),
    (TENANT_MEMBERS_WRITE_PERMISSION, RoutePolicy::Tenant),
];

pub(crate) fn routes<B: SecurityBackend>(
    router: PolicyRouter,
    state: AppState,
    security: Arc<Security<B>>,
) -> PolicyRouter {
    let tenant_collection = "/api/v1/tenant/members";
    let tenant_member = "/api/v1/tenant/members/{member_id}";
    let tenant_restore = "/api/v1/tenant/members/{member_id}/restore";

    router
        .route(
            tenant_collection,
            policy_route(
                get(handler::list_tenant).with_state(state.clone()),
                security.clone(),
                RoutePolicy::Tenant,
                TENANT_MEMBERS_READ_PERMISSION,
            ),
        )
        .route(
            tenant_collection,
            policy_route(
                post(handler::add_tenant).with_state(state.clone()),
                security.clone(),
                RoutePolicy::Tenant,
                TENANT_MEMBERS_WRITE_PERMISSION,
            ),
        )
        .route(
            tenant_member,
            policy_route(
                get(handler::get_tenant).with_state(state.clone()),
                security.clone(),
                RoutePolicy::Tenant,
                TENANT_MEMBERS_READ_PERMISSION,
            ),
        )
        .route(
            tenant_member,
            policy_route(
                patch(handler::update_tenant).with_state(state.clone()),
                security.clone(),
                RoutePolicy::Tenant,
                TENANT_MEMBERS_WRITE_PERMISSION,
            ),
        )
        .route(
            tenant_restore,
            policy_route(
                post(handler::restore_tenant).with_state(state),
                security,
                RoutePolicy::Tenant,
                TENANT_MEMBERS_WRITE_PERMISSION,
            ),
        )
}
