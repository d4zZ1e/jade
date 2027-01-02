use super::dto::{CreateTenantRequest, ListTenantsQuery, TenantResponse, UpdateTenantRequest};
use super::error::TenantError;
use crate::tenant::domain::{TenantFilter, TenantStatus, ValidationIssue};
use crate::{AppState, AuditActor};
use axum::{
    Extension, Json,
    extract::State,
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use iam_http::{ApiJson, ApiPath, ApiQuery, Success};
use iam_http::{RequestContext, SnowflakeId};

pub(super) async fn create(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiJson(request): ApiJson<CreateTenantRequest>,
) -> Result<Response, TenantError> {
    let actor = actor(&context)?;
    let tenant = state.services.tenant.create(request.into(), actor).await?;
    let tenant_id = tenant.id;
    let location = HeaderValue::from_str(&format!("/api/v1/tenants/{tenant_id}"))
        .map_err(|_| TenantError::Internal)?;
    let mut response = (
        StatusCode::OK,
        Json(Success::new(
            TenantResponse::from(tenant),
            context.request_id,
        )),
    )
        .into_response();
    response.headers_mut().insert(header::LOCATION, location);
    Ok(response)
}

pub(super) async fn list(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiQuery(query): ApiQuery<ListTenantsQuery>,
) -> Result<Response, TenantError> {
    let filter = match query.status.as_deref() {
        None => TenantFilter::default(),
        Some(status) => TenantFilter {
            status: Some(TenantStatus::parse(status).ok_or_else(|| {
                TenantError::Validation(vec![ValidationIssue::new(
                    "status",
                    "INVALID_STATUS",
                    "Status must be active or disabled",
                )])
            })?),
        },
    };
    let (tenants, pagination) = state
        .services
        .tenant
        .list(filter, query.page_request())
        .await?;
    Ok(Json(iam_http::PaginatedSuccess::new(
        tenants.into_iter().map(TenantResponse::from).collect(),
        pagination,
        context.request_id,
    ))
    .into_response())
}

pub(super) async fn get(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiPath(tenant_id): ApiPath<SnowflakeId>,
) -> Result<Response, TenantError> {
    let tenant = state.services.tenant.get(tenant_id).await?;
    Ok(Json(Success::new(
        TenantResponse::from(tenant),
        context.request_id,
    ))
    .into_response())
}

pub(super) async fn update(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiPath(tenant_id): ApiPath<SnowflakeId>,
    ApiJson(request): ApiJson<UpdateTenantRequest>,
) -> Result<Response, TenantError> {
    let actor = actor(&context)?;
    let changes = request.into_changes()?;
    let tenant = state
        .services
        .tenant
        .update(tenant_id, changes, actor)
        .await?;
    Ok(Json(Success::new(
        TenantResponse::from(tenant),
        context.request_id,
    ))
    .into_response())
}

fn actor(context: &RequestContext) -> Result<AuditActor, TenantError> {
    AuditActor::platform_from(context).ok_or(TenantError::Unauthenticated)
}
