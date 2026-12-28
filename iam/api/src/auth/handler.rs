use super::{
    dto::{LoginRequest, LoginResponse, RefreshRequest, RefreshResponse},
    error::AuthError,
};
use crate::AppState;
use axum::{
    Extension, Json,
    extract::State,
    response::{IntoResponse, Response},
};
use iam_core::RequestContext;
use iam_http::{ApiJson, Success};

pub(super) async fn login(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiJson(request): ApiJson<LoginRequest>,
) -> Result<Response, AuthError> {
    let pair = state
        .services
        .auth
        .login(request.username, request.password, context.client_ip)
        .await?;
    Ok(Json(Success {
        data: LoginResponse::from(pair),
        request_id: context.request_id,
    })
    .into_response())
}

pub(super) async fn refresh(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiJson(request): ApiJson<RefreshRequest>,
) -> Result<Response, AuthError> {
    let access = state.services.auth.refresh(request.refresh_token).await?;
    Ok(Json(Success {
        data: RefreshResponse::new(access),
        request_id: context.request_id,
    })
    .into_response())
}
