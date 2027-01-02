use super::{
    dto::{LoginRequest, LoginResponse, RefreshRequest, RefreshResponse, SwitchTenantRequest},
    error::AuthError,
};
use crate::AppState;
use axum::{
    Extension, Json,
    extract::State,
    response::{IntoResponse, Response},
};
use iam_http::RequestContext;
use iam_http::{ApiJson, Success};

pub(super) async fn login(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiJson(request): ApiJson<LoginRequest>,
) -> Result<Response, AuthError> {
    let session = state
        .services
        .auth
        .login(request.username, request.password, context.client_ip)
        .await?;
    Ok(Json(Success::new(
        LoginResponse::from(session),
        context.request_id,
    ))
    .into_response())
}

pub(super) async fn refresh(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiJson(request): ApiJson<RefreshRequest>,
) -> Result<Response, AuthError> {
    let access = state.services.auth.refresh(request.refresh_token).await?;
    Ok(Json(Success::new(
        RefreshResponse::new(access),
        context.request_id,
    ))
    .into_response())
}

pub(super) async fn switch_tenant(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiJson(request): ApiJson<SwitchTenantRequest>,
) -> Result<Response, AuthError> {
    let principal = context
        .principal
        .as_ref()
        .ok_or(AuthError::AuthenticationRequired)?;
    let session = state
        .services
        .auth
        .switch_tenant(principal.identity().user_id(), request.tenant_id)
        .await?;
    Ok(Json(Success::new(
        LoginResponse::from(session),
        context.request_id,
    ))
    .into_response())
}
