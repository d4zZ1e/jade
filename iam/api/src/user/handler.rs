use super::{
    domain::{UserFilter, UserStatus, ValidationIssue},
    dto::{CreateUserRequest, ListUsersQuery, UpdateUserRequest, UserListResponse, UserResponse},
    error::UserError,
};
use crate::{AppState, AuditActor};
use axum::{
    Extension, Json,
    extract::State,
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use iam_core::{RequestContext, SnowflakeId};
use iam_http::{ApiJson, ApiPath, ApiQuery, Success};

pub(super) async fn create(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiJson(request): ApiJson<CreateUserRequest>,
) -> Result<Response, UserError> {
    let actor = actor(&context)?;
    let user = state.services.user.create(request.into(), actor).await?;
    let user_id = user.id;
    let location = HeaderValue::from_str(&format!("/api/v1/users/{user_id}"))
        .map_err(|_| UserError::Internal)?;
    let mut response = (
        StatusCode::CREATED,
        Json(Success {
            data: UserResponse::from(user),
            request_id: context.request_id,
        }),
    )
        .into_response();
    response.headers_mut().insert(header::LOCATION, location);
    Ok(response)
}

pub(super) async fn list(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiQuery(query): ApiQuery<ListUsersQuery>,
) -> Result<Response, UserError> {
    let filter = match query.status.as_deref() {
        None => UserFilter::default(),
        Some(status) => UserFilter {
            status: Some(UserStatus::parse(status).ok_or_else(|| {
                UserError::Validation(vec![ValidationIssue::new(
                    "status",
                    "INVALID_STATUS",
                    "Status must be active or disabled",
                )])
            })?),
        },
    };
    let (users, pagination) = state
        .services
        .user
        .list(filter, query.page_request())
        .await?;
    Ok(Json(UserListResponse {
        data: users.into_iter().map(UserResponse::from).collect(),
        pagination,
        request_id: context.request_id,
    })
    .into_response())
}

pub(super) async fn get(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiPath(user_id): ApiPath<SnowflakeId>,
) -> Result<Response, UserError> {
    let user = state.services.user.get(user_id).await?;
    Ok(Json(Success {
        data: UserResponse::from(user),
        request_id: context.request_id,
    })
    .into_response())
}

pub(super) async fn update(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiPath(user_id): ApiPath<SnowflakeId>,
    ApiJson(request): ApiJson<UpdateUserRequest>,
) -> Result<Response, UserError> {
    let actor = actor(&context)?;
    let changes = request.into_changes()?;
    let user = state.services.user.update(user_id, changes, actor).await?;
    Ok(Json(Success {
        data: UserResponse::from(user),
        request_id: context.request_id,
    })
    .into_response())
}

fn actor(context: &RequestContext) -> Result<AuditActor, UserError> {
    AuditActor::platform_from(context).ok_or(UserError::Unauthenticated)
}
