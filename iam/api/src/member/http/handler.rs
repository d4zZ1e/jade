use super::dto::{CreateMemberRequest, ListMembersQuery, MemberResponse, UpdateMemberRequest};
use super::error::MemberError;
use crate::AppState;
use crate::member::domain::Member;
use axum::{
    Extension, Json,
    extract::State,
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use iam_http::{ApiJson, ApiPath, ApiQuery, Success};
use iam_http::{PrincipalScope, RequestContext, RequestId, SnowflakeId, TenantContext};

pub(super) async fn list_tenant(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiQuery(query): ApiQuery<ListMembersQuery>,
) -> Result<Response, MemberError> {
    let tenant = tenant_context(&context)?;
    let filter = query.filter()?;
    let (members, pagination) = state
        .services
        .member
        .list_for_tenant(tenant, filter, query.page_request())
        .await?;
    Ok(list_response(members, pagination, context.request_id))
}

pub(super) async fn get_tenant(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiPath(member_id): ApiPath<SnowflakeId>,
) -> Result<Response, MemberError> {
    let tenant = tenant_context(&context)?;
    let member = state
        .services
        .member
        .get_for_tenant(tenant, member_id)
        .await?;
    Ok(single_response(member, context.request_id))
}

pub(super) async fn add_tenant(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiJson(request): ApiJson<CreateMemberRequest>,
) -> Result<Response, MemberError> {
    let tenant = tenant_context(&context)?;
    let member = state
        .services
        .member_commands
        .add_for_tenant(tenant, request.into(), context.request_id)
        .await?;
    let location = format!("/api/v1/tenant/members/{}", member.id);
    created_response(member, context.request_id, &location)
}

pub(super) async fn update_tenant(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiPath(member_id): ApiPath<SnowflakeId>,
    ApiJson(request): ApiJson<UpdateMemberRequest>,
) -> Result<Response, MemberError> {
    let tenant = tenant_context(&context)?;
    let changes = request.into_changes()?;
    let member = state
        .services
        .member_commands
        .update_for_tenant(tenant, member_id, changes, context.request_id)
        .await?;
    Ok(single_response(member, context.request_id))
}

pub(super) async fn restore_tenant(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiPath(member_id): ApiPath<SnowflakeId>,
) -> Result<Response, MemberError> {
    let tenant = tenant_context(&context)?;
    let member = state
        .services
        .member_commands
        .restore_for_tenant(tenant, member_id, context.request_id)
        .await?;
    Ok(single_response(member, context.request_id))
}

fn list_response(
    members: Vec<Member>,
    pagination: iam_http::Pagination,
    request_id: RequestId,
) -> Response {
    Json(iam_http::PaginatedSuccess::new(
        members.into_iter().map(MemberResponse::from).collect(),
        pagination,
        request_id,
    ))
    .into_response()
}

fn single_response(member: Member, request_id: RequestId) -> Response {
    Json(Success::new(MemberResponse::from(member), request_id)).into_response()
}

fn created_response(
    member: Member,
    request_id: RequestId,
    location: &str,
) -> Result<Response, MemberError> {
    let location = HeaderValue::from_str(location).map_err(|_| MemberError::Internal)?;
    let mut response = (
        StatusCode::OK,
        Json(Success::new(MemberResponse::from(member), request_id)),
    )
        .into_response();
    response.headers_mut().insert(header::LOCATION, location);
    Ok(response)
}

fn tenant_context(context: &RequestContext) -> Result<&TenantContext, MemberError> {
    let principal = context
        .principal
        .as_ref()
        .ok_or(MemberError::TenantAccessDenied)?;
    if principal.scope() != PrincipalScope::Tenant {
        return Err(MemberError::TenantAccessDenied);
    }
    principal.tenant().ok_or(MemberError::TenantAccessDenied)
}
