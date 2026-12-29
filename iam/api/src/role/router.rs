use super::handler;
use crate::AppState;
use axum::routing::{delete, get, patch, post, put};
use iam_core::{RoutePolicy, Security, SecurityBackend};
use iam_http::{PolicyRouter, policy_route};
use std::sync::Arc;

pub(super) const TENANT_ROLES_READ_PERMISSION: &str = "iam:role:read";
pub(super) const TENANT_ROLES_CREATE_PERMISSION: &str = "iam:role:create";
pub(super) const TENANT_ROLES_UPDATE_PERMISSION: &str = "iam:role:update";
pub(super) const TENANT_ROLES_DELETE_PERMISSION: &str = "iam:role:delete";
pub(super) const TENANT_ROLES_ASSIGN_PERMISSION: &str = "iam:role:assign";
pub(super) const TENANT_PERMISSIONS_GRANT_PERMISSION: &str = "iam:permission:grant";
pub(super) const TENANT_PERMISSIONS_REVOKE_PERMISSION: &str = "iam:permission:revoke";

pub(super) const PLATFORM_ROLES_READ_PERMISSION: &str = "platform:role:read";
pub(super) const PLATFORM_ROLES_CREATE_PERMISSION: &str = "platform:role:create";
pub(super) const PLATFORM_ROLES_UPDATE_PERMISSION: &str = "platform:role:update";
pub(super) const PLATFORM_ROLES_DELETE_PERMISSION: &str = "platform:role:delete";
pub(super) const PLATFORM_ROLES_ASSIGN_PERMISSION: &str = "platform:role:assign";
pub(super) const PLATFORM_PERMISSIONS_GRANT_PERMISSION: &str = "platform:permission:grant";
pub(super) const PLATFORM_PERMISSIONS_REVOKE_PERMISSION: &str = "platform:permission:revoke";

#[cfg(test)]
pub(crate) const ROUTE_PERMISSIONS: &[(&str, RoutePolicy)] = &[
    (TENANT_ROLES_READ_PERMISSION, RoutePolicy::Tenant),
    (TENANT_ROLES_CREATE_PERMISSION, RoutePolicy::Tenant),
    (TENANT_ROLES_UPDATE_PERMISSION, RoutePolicy::Tenant),
    (TENANT_ROLES_DELETE_PERMISSION, RoutePolicy::Tenant),
    (TENANT_ROLES_ASSIGN_PERMISSION, RoutePolicy::Tenant),
    (TENANT_PERMISSIONS_GRANT_PERMISSION, RoutePolicy::Tenant),
    (TENANT_PERMISSIONS_REVOKE_PERMISSION, RoutePolicy::Tenant),
    (PLATFORM_ROLES_READ_PERMISSION, RoutePolicy::Platform),
    (PLATFORM_ROLES_CREATE_PERMISSION, RoutePolicy::Platform),
    (PLATFORM_ROLES_UPDATE_PERMISSION, RoutePolicy::Platform),
    (PLATFORM_ROLES_DELETE_PERMISSION, RoutePolicy::Platform),
    (PLATFORM_ROLES_ASSIGN_PERMISSION, RoutePolicy::Platform),
    (PLATFORM_PERMISSIONS_GRANT_PERMISSION, RoutePolicy::Platform),
    (
        PLATFORM_PERMISSIONS_REVOKE_PERMISSION,
        RoutePolicy::Platform,
    ),
];

pub(crate) fn routes<B: SecurityBackend>(
    router: PolicyRouter,
    state: AppState,
    security: Arc<Security<B>>,
) -> PolicyRouter {
    router
        .route(
            "/api/v1/tenant/roles",
            policy_route(
                get(handler::list_tenant_roles).with_state(state.clone()),
                security.clone(),
                RoutePolicy::Tenant,
                TENANT_ROLES_READ_PERMISSION,
            ),
        )
        .route(
            "/api/v1/tenant/roles",
            policy_route(
                post(handler::create_tenant_role).with_state(state.clone()),
                security.clone(),
                RoutePolicy::Tenant,
                TENANT_ROLES_CREATE_PERMISSION,
            ),
        )
        .route(
            "/api/v1/tenant/roles/{role_id}",
            policy_route(
                get(handler::get_tenant_role).with_state(state.clone()),
                security.clone(),
                RoutePolicy::Tenant,
                TENANT_ROLES_READ_PERMISSION,
            ),
        )
        .route(
            "/api/v1/tenant/roles/{role_id}",
            policy_route(
                patch(handler::update_tenant_role).with_state(state.clone()),
                security.clone(),
                RoutePolicy::Tenant,
                TENANT_ROLES_UPDATE_PERMISSION,
            ),
        )
        .route(
            "/api/v1/tenant/roles/{role_id}",
            policy_route(
                delete(handler::delete_tenant_role).with_state(state.clone()),
                security.clone(),
                RoutePolicy::Tenant,
                TENANT_ROLES_DELETE_PERMISSION,
            ),
        )
        .route(
            "/api/v1/tenant/roles/{role_id}/permissions",
            policy_route(
                get(handler::list_tenant_role_permissions).with_state(state.clone()),
                security.clone(),
                RoutePolicy::Tenant,
                crate::resource::TENANT_PERMISSIONS_READ_PERMISSION,
            ),
        )
        .route(
            "/api/v1/tenant/roles/{role_id}/permissions",
            policy_route(
                post(handler::grant_tenant_role_permission).with_state(state.clone()),
                security.clone(),
                RoutePolicy::Tenant,
                TENANT_PERMISSIONS_GRANT_PERMISSION,
            ),
        )
        .route(
            "/api/v1/tenant/roles/{role_id}/permissions/{permission_id}",
            policy_route(
                delete(handler::revoke_tenant_role_permission).with_state(state.clone()),
                security.clone(),
                RoutePolicy::Tenant,
                TENANT_PERMISSIONS_REVOKE_PERMISSION,
            ),
        )
        .route(
            "/api/v1/tenant/members/{member_id}/roles",
            policy_route(
                get(handler::list_tenant_member_roles).with_state(state.clone()),
                security.clone(),
                RoutePolicy::Tenant,
                TENANT_ROLES_READ_PERMISSION,
            ),
        )
        .route(
            "/api/v1/tenant/members/{member_id}/roles/{role_id}",
            policy_route(
                put(handler::assign_tenant_member_role).with_state(state.clone()),
                security.clone(),
                RoutePolicy::Tenant,
                TENANT_ROLES_ASSIGN_PERMISSION,
            ),
        )
        .route(
            "/api/v1/tenant/members/{member_id}/roles/{role_id}",
            policy_route(
                delete(handler::unassign_tenant_member_role).with_state(state.clone()),
                security.clone(),
                RoutePolicy::Tenant,
                TENANT_ROLES_ASSIGN_PERMISSION,
            ),
        )
        .route(
            "/api/v1/platform/roles",
            policy_route(
                get(handler::list_platform_roles).with_state(state.clone()),
                security.clone(),
                RoutePolicy::Platform,
                PLATFORM_ROLES_READ_PERMISSION,
            ),
        )
        .route(
            "/api/v1/platform/roles",
            policy_route(
                post(handler::create_platform_role).with_state(state.clone()),
                security.clone(),
                RoutePolicy::Platform,
                PLATFORM_ROLES_CREATE_PERMISSION,
            ),
        )
        .route(
            "/api/v1/platform/roles/{role_id}",
            policy_route(
                get(handler::get_platform_role).with_state(state.clone()),
                security.clone(),
                RoutePolicy::Platform,
                PLATFORM_ROLES_READ_PERMISSION,
            ),
        )
        .route(
            "/api/v1/platform/roles/{role_id}",
            policy_route(
                patch(handler::update_platform_role).with_state(state.clone()),
                security.clone(),
                RoutePolicy::Platform,
                PLATFORM_ROLES_UPDATE_PERMISSION,
            ),
        )
        .route(
            "/api/v1/platform/roles/{role_id}",
            policy_route(
                delete(handler::delete_platform_role).with_state(state.clone()),
                security.clone(),
                RoutePolicy::Platform,
                PLATFORM_ROLES_DELETE_PERMISSION,
            ),
        )
        .route(
            "/api/v1/platform/roles/{role_id}/permissions",
            policy_route(
                get(handler::list_platform_role_permissions).with_state(state.clone()),
                security.clone(),
                RoutePolicy::Platform,
                crate::resource::PLATFORM_PERMISSIONS_READ_PERMISSION,
            ),
        )
        .route(
            "/api/v1/platform/roles/{role_id}/permissions",
            policy_route(
                post(handler::grant_platform_role_permission).with_state(state.clone()),
                security.clone(),
                RoutePolicy::Platform,
                PLATFORM_PERMISSIONS_GRANT_PERMISSION,
            ),
        )
        .route(
            "/api/v1/platform/roles/{role_id}/permissions/{permission_id}",
            policy_route(
                delete(handler::revoke_platform_role_permission).with_state(state.clone()),
                security.clone(),
                RoutePolicy::Platform,
                PLATFORM_PERMISSIONS_REVOKE_PERMISSION,
            ),
        )
        .route(
            "/api/v1/platform/users/{user_id}/roles",
            policy_route(
                get(handler::list_platform_user_roles).with_state(state.clone()),
                security.clone(),
                RoutePolicy::Platform,
                PLATFORM_ROLES_READ_PERMISSION,
            ),
        )
        .route(
            "/api/v1/platform/users/{user_id}/roles/{role_id}",
            policy_route(
                put(handler::assign_platform_user_role).with_state(state.clone()),
                security.clone(),
                RoutePolicy::Platform,
                PLATFORM_ROLES_ASSIGN_PERMISSION,
            ),
        )
        .route(
            "/api/v1/platform/users/{user_id}/roles/{role_id}",
            policy_route(
                delete(handler::unassign_platform_user_role).with_state(state.clone()),
                security.clone(),
                RoutePolicy::Platform,
                PLATFORM_ROLES_ASSIGN_PERMISSION,
            ),
        )
        .route(
            "/api/v1/platform/tenants/{tenant_id}/roles",
            policy_route(
                get(handler::list_platform_tenant_roles).with_state(state.clone()),
                security.clone(),
                RoutePolicy::Platform,
                PLATFORM_ROLES_READ_PERMISSION,
            ),
        )
        .route(
            "/api/v1/platform/tenants/{tenant_id}/members/{member_id}/roles",
            policy_route(
                get(handler::list_platform_tenant_member_roles).with_state(state.clone()),
                security.clone(),
                RoutePolicy::Platform,
                PLATFORM_ROLES_READ_PERMISSION,
            ),
        )
        .route(
            "/api/v1/platform/tenants/{tenant_id}/members/{member_id}/roles/{role_id}",
            policy_route(
                put(handler::assign_platform_tenant_member_role).with_state(state.clone()),
                security.clone(),
                RoutePolicy::Platform,
                PLATFORM_ROLES_ASSIGN_PERMISSION,
            ),
        )
        .route(
            "/api/v1/platform/tenants/{tenant_id}/members/{member_id}/roles/{role_id}",
            policy_route(
                delete(handler::unassign_platform_tenant_member_role).with_state(state),
                security,
                RoutePolicy::Platform,
                PLATFORM_ROLES_ASSIGN_PERMISSION,
            ),
        )
}
