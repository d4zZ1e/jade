use super::{
    dto::{
        ListPlatformPermissionsQuery, ListPlatformResourcesQuery, ListTenantPermissionsQuery,
        PermissionListResponse, PermissionResponse, ResourceListResponse, ResourceResponse,
    },
    error::ResourceError,
};
use crate::AppState;
use axum::{
    Extension, Json,
    extract::State,
    response::{IntoResponse, Response},
};
use iam_core::RequestContext;
use iam_http::ApiQuery;

pub(super) async fn list_tenant_permissions(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiQuery(query): ApiQuery<ListTenantPermissionsQuery>,
) -> Result<Response, ResourceError> {
    let (permissions, pagination) = state
        .services
        .catalog
        .list_permissions(query.filter(), query.page_request())
        .await?;
    Ok(Json(PermissionListResponse {
        data: permissions
            .into_iter()
            .map(PermissionResponse::from)
            .collect(),
        pagination,
        request_id: context.request_id,
    })
    .into_response())
}

pub(super) async fn list_platform_resources(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiQuery(query): ApiQuery<ListPlatformResourcesQuery>,
) -> Result<Response, ResourceError> {
    let (resources, pagination) = state
        .services
        .catalog
        .list_resources(query.filter()?, query.page_request())
        .await?;
    Ok(Json(ResourceListResponse {
        data: resources.into_iter().map(ResourceResponse::from).collect(),
        pagination,
        request_id: context.request_id,
    })
    .into_response())
}

pub(super) async fn list_platform_permissions(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiQuery(query): ApiQuery<ListPlatformPermissionsQuery>,
) -> Result<Response, ResourceError> {
    let (permissions, pagination) = state
        .services
        .catalog
        .list_permissions(query.filter()?, query.page_request())
        .await?;
    Ok(Json(PermissionListResponse {
        data: permissions
            .into_iter()
            .map(PermissionResponse::from)
            .collect(),
        pagination,
        request_id: context.request_id,
    })
    .into_response())
}
