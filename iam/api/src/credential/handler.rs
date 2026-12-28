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
use iam_core::{RequestContext, SnowflakeId};
use iam_http::{ApiJson, ApiPath, Success};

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
    Ok(Json(Success {
        data: CredentialMetadataResponse::from(metadata),
        request_id: context.request_id,
    })
    .into_response())
}

pub(super) async fn put(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiPath(user_id): ApiPath<SnowflakeId>,
    ApiJson(request): ApiJson<SetCredentialRequest>,
) -> Result<Response, CredentialError> {
    let actor = actor(&context)?;
    let (metadata, created) = state
        .services
        .credential
        .set_password(user_id, request.password, actor)
        .await?;
    let status = if created {
        StatusCode::CREATED
    } else {
        StatusCode::OK
    };
    Ok((
        status,
        Json(Success {
            data: CredentialMetadataResponse::from(metadata),
            request_id: context.request_id,
        }),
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
        .credential
        .revoke_password(user_id, actor)
        .await?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

fn actor(context: &RequestContext) -> Result<AuditActor, CredentialError> {
    AuditActor::platform_from(context).ok_or(CredentialError::Unauthenticated)
}
