use super::{
    dto::{CredentialMetadataResponse, SetCredentialRequest},
    error::CredentialError,
};
use crate::{AppState, AuditActor};
use axum::{
    Extension, Json,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use iam_http::{ApiJson, ApiPath, Success};
use iam_http::{RequestContext, SnowflakeId};

pub(super) async fn get(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiPath(user_id): ApiPath<SnowflakeId>,
) -> Result<Response, CredentialError> {
    let metadata = state
        .services
        .credential
        .get_password_metadata(user_id)
        .await?;
    Ok(Json(Success::new(
        CredentialMetadataResponse::from(metadata),
        context.request_id,
    ))
    .into_response())
}

pub(super) async fn put(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiPath(user_id): ApiPath<SnowflakeId>,
    ApiJson(request): ApiJson<SetCredentialRequest>,
) -> Result<Response, CredentialError> {
    let actor = actor(&context)?;
    let (metadata, _) = state
        .services
        .credential_commands
        .set_password(user_id, request.password, actor)
        .await?;
    let status = StatusCode::OK;
    Ok((
        status,
        Json(Success::new(
            CredentialMetadataResponse::from(metadata),
            context.request_id,
        )),
    )
        .into_response())
}

pub(super) async fn delete(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiPath(user_id): ApiPath<SnowflakeId>,
) -> Result<Response, CredentialError> {
    let actor = actor(&context)?;
    state
        .services
        .credential_commands
        .revoke_password(user_id, actor)
        .await?;
    Ok(Json(Success::empty(context.request_id)).into_response())
}

fn actor(context: &RequestContext) -> Result<AuditActor, CredentialError> {
    AuditActor::platform_from(context).ok_or(CredentialError::Unauthenticated)
}
