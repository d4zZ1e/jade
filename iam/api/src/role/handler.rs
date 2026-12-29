use super::{
    dto::{
        CreateRoleRequest, DeleteRoleQuery, GrantPermissionRequest, ListRolesQuery,
        RolePermissionResponse, RoleResponse, UpdateRoleRequest,
    },
    error::RoleError,
};
use crate::{AppState, AuditActor, Permission, Role};
use axum::{
    Extension, Json,
    extract::State,
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use iam_http::{ApiJson, ApiPath, ApiQuery, Success};
use iam_http::{PrincipalScope, RequestContext, RequestId, SnowflakeId, TenantContext};

pub(super) async fn list_tenant_roles(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiQuery(query): ApiQuery<ListRolesQuery>,
) -> Result<Response, RoleError> {
    let tenant = tenant_context(&context)?;
    let filter = query.filter()?;
    let (roles, pagination) = state
        .services
        .role
        .list_for_tenant(tenant, filter, query.page_request())
        .await?;
    Ok(list_response(roles, pagination, context.request_id))
}

pub(super) async fn create_tenant_role(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiJson(request): ApiJson<CreateRoleRequest>,
) -> Result<Response, RoleError> {
    let tenant = tenant_context(&context)?;
    let role = state
        .services
        .role
        .create_for_tenant(tenant, request.into(), context.request_id)
        .await?;
    let location = format!("/api/v1/tenant/roles/{}", role.id);
    created_role_response(role, context.request_id, &location)
}

pub(super) async fn get_tenant_role(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiPath(role_id): ApiPath<SnowflakeId>,
) -> Result<Response, RoleError> {
    let tenant = tenant_context(&context)?;
    let role = state.services.role.get_for_tenant(tenant, role_id).await?;
    Ok(single_role_response(role, context.request_id))
}

pub(super) async fn update_tenant_role(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiPath(role_id): ApiPath<SnowflakeId>,
    ApiJson(request): ApiJson<UpdateRoleRequest>,
) -> Result<Response, RoleError> {
    let tenant = tenant_context(&context)?;
    let changes = request.into_changes()?;
    let role = state
        .services
        .role
        .update_for_tenant(tenant, role_id, changes, context.request_id)
        .await?;
    Ok(single_role_response(role, context.request_id))
}

pub(super) async fn delete_tenant_role(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiPath(role_id): ApiPath<SnowflakeId>,
    ApiQuery(query): ApiQuery<DeleteRoleQuery>,
) -> Result<Response, RoleError> {
    let tenant = tenant_context(&context)?;
    state
        .services
        .role
        .delete_for_tenant(tenant, role_id, query.version(), context.request_id)
        .await?;
    Ok(Json(Success::empty(context.request_id)).into_response())
}

pub(super) async fn list_tenant_role_permissions(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiPath(role_id): ApiPath<SnowflakeId>,
) -> Result<Response, RoleError> {
    let tenant = tenant_context(&context)?;
    let permissions = state
        .services
        .role
        .list_role_permissions_for_tenant(tenant, role_id)
        .await?;
    Ok(permission_list_response(permissions, context.request_id))
}

pub(super) async fn grant_tenant_role_permission(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiPath(role_id): ApiPath<SnowflakeId>,
    ApiJson(request): ApiJson<GrantPermissionRequest>,
) -> Result<Response, RoleError> {
    let tenant = tenant_context(&context)?;
    let permission = state
        .services
        .role
        .grant_permission_for_tenant(
            tenant,
            role_id,
            &request.permission_code,
            context.request_id,
        )
        .await?;
    let location = format!(
        "/api/v1/tenant/roles/{role_id}/permissions/{}",
        permission.id
    );
    created_permission_response(permission, context.request_id, &location)
}

pub(super) async fn revoke_tenant_role_permission(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiPath((role_id, permission_id)): ApiPath<(SnowflakeId, SnowflakeId)>,
) -> Result<Response, RoleError> {
    let tenant = tenant_context(&context)?;
    state
        .services
        .role
        .revoke_permission_for_tenant(tenant, role_id, permission_id, context.request_id)
        .await?;
    Ok(Json(Success::empty(context.request_id)).into_response())
}

pub(super) async fn list_tenant_member_roles(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiPath(member_id): ApiPath<SnowflakeId>,
) -> Result<Response, RoleError> {
    let tenant = tenant_context(&context)?;
    let roles = state
        .services
        .role
        .list_member_roles_for_tenant(tenant, member_id)
        .await?;
    Ok(role_array_response(roles, context.request_id))
}

pub(super) async fn assign_tenant_member_role(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiPath((member_id, role_id)): ApiPath<(SnowflakeId, SnowflakeId)>,
) -> Result<Response, RoleError> {
    let tenant = tenant_context(&context)?;
    state
        .services
        .role
        .assign_member_role_for_tenant(tenant, member_id, role_id, context.request_id)
        .await?;
    Ok(Json(Success::empty(context.request_id)).into_response())
}

pub(super) async fn unassign_tenant_member_role(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiPath((member_id, role_id)): ApiPath<(SnowflakeId, SnowflakeId)>,
) -> Result<Response, RoleError> {
    let tenant = tenant_context(&context)?;
    state
        .services
        .role
        .unassign_member_role_for_tenant(tenant, member_id, role_id, context.request_id)
        .await?;
    Ok(Json(Success::empty(context.request_id)).into_response())
}

pub(super) async fn list_platform_roles(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiQuery(query): ApiQuery<ListRolesQuery>,
) -> Result<Response, RoleError> {
    let filter = query.filter()?;
    let (roles, pagination) = state
        .services
        .role
        .list_platform(filter, query.page_request())
        .await?;
    Ok(list_response(roles, pagination, context.request_id))
}

pub(super) async fn create_platform_role(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiJson(request): ApiJson<CreateRoleRequest>,
) -> Result<Response, RoleError> {
    let actor = platform_actor(&context)?;
    let role = state
        .services
        .role
        .create_platform(request.into(), actor)
        .await?;
    let location = format!("/api/v1/platform/roles/{}", role.id);
    created_role_response(role, context.request_id, &location)
}

pub(super) async fn get_platform_role(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiPath(role_id): ApiPath<SnowflakeId>,
) -> Result<Response, RoleError> {
    let role = state.services.role.get_platform(role_id).await?;
    Ok(single_role_response(role, context.request_id))
}

pub(super) async fn update_platform_role(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiPath(role_id): ApiPath<SnowflakeId>,
    ApiJson(request): ApiJson<UpdateRoleRequest>,
) -> Result<Response, RoleError> {
    let actor = platform_actor(&context)?;
    let changes = request.into_changes()?;
    let role = state
        .services
        .role
        .update_platform(role_id, changes, actor)
        .await?;
    Ok(single_role_response(role, context.request_id))
}

pub(super) async fn delete_platform_role(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiPath(role_id): ApiPath<SnowflakeId>,
    ApiQuery(query): ApiQuery<DeleteRoleQuery>,
) -> Result<Response, RoleError> {
    let actor = platform_actor(&context)?;
    state
        .services
        .role
        .delete_platform(role_id, query.version(), actor)
        .await?;
    Ok(Json(Success::empty(context.request_id)).into_response())
}

pub(super) async fn list_platform_role_permissions(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiPath(role_id): ApiPath<SnowflakeId>,
) -> Result<Response, RoleError> {
    let permissions = state
        .services
        .role
        .list_role_permissions_for_platform(role_id)
        .await?;
    Ok(permission_list_response(permissions, context.request_id))
}

pub(super) async fn grant_platform_role_permission(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiPath(role_id): ApiPath<SnowflakeId>,
    ApiJson(request): ApiJson<GrantPermissionRequest>,
) -> Result<Response, RoleError> {
    let actor = platform_actor(&context)?;
    let permission = state
        .services
        .role
        .grant_permission_for_platform(role_id, &request.permission_code, actor)
        .await?;
    let location = format!(
        "/api/v1/platform/roles/{role_id}/permissions/{}",
        permission.id
    );
    created_permission_response(permission, context.request_id, &location)
}

pub(super) async fn revoke_platform_role_permission(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiPath((role_id, permission_id)): ApiPath<(SnowflakeId, SnowflakeId)>,
) -> Result<Response, RoleError> {
    let actor = platform_actor(&context)?;
    state
        .services
        .role
        .revoke_permission_for_platform(role_id, permission_id, actor)
        .await?;
    Ok(Json(Success::empty(context.request_id)).into_response())
}

pub(super) async fn list_platform_user_roles(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiPath(user_id): ApiPath<SnowflakeId>,
) -> Result<Response, RoleError> {
    let roles = state
        .services
        .role
        .list_platform_user_roles(user_id)
        .await?;
    Ok(role_array_response(roles, context.request_id))
}

pub(super) async fn assign_platform_user_role(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiPath((user_id, role_id)): ApiPath<(SnowflakeId, SnowflakeId)>,
) -> Result<Response, RoleError> {
    let actor = platform_actor(&context)?;
    state
        .services
        .role
        .assign_platform_user_role(user_id, role_id, actor)
        .await?;
    Ok(Json(Success::empty(context.request_id)).into_response())
}

pub(super) async fn unassign_platform_user_role(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiPath((user_id, role_id)): ApiPath<(SnowflakeId, SnowflakeId)>,
) -> Result<Response, RoleError> {
    let actor = platform_actor(&context)?;
    state
        .services
        .role
        .unassign_platform_user_role(user_id, role_id, actor)
        .await?;
    Ok(Json(Success::empty(context.request_id)).into_response())
}

pub(super) async fn list_platform_tenant_roles(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiPath(tenant_id): ApiPath<SnowflakeId>,
    ApiQuery(query): ApiQuery<ListRolesQuery>,
) -> Result<Response, RoleError> {
    let filter = query.filter()?;
    let (roles, pagination) = state
        .services
        .role
        .list_for_platform_tenant(tenant_id, filter, query.page_request())
        .await?;
    Ok(list_response(roles, pagination, context.request_id))
}

pub(super) async fn list_platform_tenant_member_roles(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiPath((tenant_id, member_id)): ApiPath<(SnowflakeId, SnowflakeId)>,
) -> Result<Response, RoleError> {
    let roles = state
        .services
        .role
        .list_member_roles_for_platform(tenant_id, member_id)
        .await?;
    Ok(role_array_response(roles, context.request_id))
}

pub(super) async fn assign_platform_tenant_member_role(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiPath((tenant_id, member_id, role_id)): ApiPath<(SnowflakeId, SnowflakeId, SnowflakeId)>,
) -> Result<Response, RoleError> {
    let actor = platform_actor(&context)?;
    state
        .services
        .role
        .assign_member_role_for_platform(tenant_id, member_id, role_id, actor)
        .await?;
    Ok(Json(Success::empty(context.request_id)).into_response())
}

pub(super) async fn unassign_platform_tenant_member_role(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiPath((tenant_id, member_id, role_id)): ApiPath<(SnowflakeId, SnowflakeId, SnowflakeId)>,
) -> Result<Response, RoleError> {
    let actor = platform_actor(&context)?;
    state
        .services
        .role
        .unassign_member_role_for_platform(tenant_id, member_id, role_id, actor)
        .await?;
    Ok(Json(Success::empty(context.request_id)).into_response())
}

fn list_response(
    roles: Vec<Role>,
    pagination: iam_http::Pagination,
    request_id: RequestId,
) -> Response {
    Json(iam_http::PaginatedSuccess::new(
        roles.into_iter().map(RoleResponse::from).collect(),
        pagination,
        request_id,
    ))
    .into_response()
}

fn single_role_response(role: Role, request_id: RequestId) -> Response {
    Json(Success::new(RoleResponse::from(role), request_id)).into_response()
}

fn created_role_response(
    role: Role,
    request_id: RequestId,
    location: &str,
) -> Result<Response, RoleError> {
    created_response(RoleResponse::from(role), request_id, location)
}

fn role_array_response(roles: Vec<Role>, request_id: RequestId) -> Response {
    Json(Success::new(
        roles
            .into_iter()
            .map(RoleResponse::from)
            .collect::<Vec<_>>(),
        request_id,
    ))
    .into_response()
}

fn permission_list_response(permissions: Vec<Permission>, request_id: RequestId) -> Response {
    Json(Success::new(
        permissions
            .into_iter()
            .map(RolePermissionResponse::from)
            .collect::<Vec<_>>(),
        request_id,
    ))
    .into_response()
}

fn created_permission_response(
    permission: Permission,
    request_id: RequestId,
    location: &str,
) -> Result<Response, RoleError> {
    created_response(
        RolePermissionResponse::from(permission),
        request_id,
        location,
    )
}

fn created_response<T: serde::Serialize>(
    data: T,
    request_id: RequestId,
    location: &str,
) -> Result<Response, RoleError> {
    let location = HeaderValue::from_str(location).map_err(|_| RoleError::Internal)?;
    let mut response = (StatusCode::OK, Json(Success::new(data, request_id))).into_response();
    response.headers_mut().insert(header::LOCATION, location);
    Ok(response)
}

fn tenant_context(context: &RequestContext) -> Result<&TenantContext, RoleError> {
    let principal = context
        .principal
        .as_ref()
        .ok_or(RoleError::TenantAccessDenied)?;
    if principal.scope() != PrincipalScope::Tenant {
        return Err(RoleError::TenantAccessDenied);
    }
    principal.tenant().ok_or(RoleError::TenantAccessDenied)
}

fn platform_actor(context: &RequestContext) -> Result<AuditActor, RoleError> {
    AuditActor::platform_from(context).ok_or(RoleError::Unauthenticated)
}
