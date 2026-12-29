use super::{
    dto::{
        ListPlatformPermissionsQuery, ListPlatformResourcesQuery, ListTenantPermissionsQuery,
        PermissionResponse, ResourceResponse,
    },
    error::ResourceError,
};
use crate::AppState;
use axum::{
    Extension, Json,
    extract::State,
    response::{IntoResponse, Response},
};
use iam_http::ApiQuery;
use iam_http::RequestContext;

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
    Ok(Json(iam_http::PaginatedSuccess::new(
        permissions
            .into_iter()
            .map(PermissionResponse::from)
            .collect(),
        pagination,
        context.request_id,
    ))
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
    Ok(Json(iam_http::PaginatedSuccess::new(
        resources.into_iter().map(ResourceResponse::from).collect(),
        pagination,
        context.request_id,
    ))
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
    Ok(Json(iam_http::PaginatedSuccess::new(
        permissions
            .into_iter()
            .map(PermissionResponse::from)
            .collect(),
        pagination,
        context.request_id,
    ))
    .into_response())
}
