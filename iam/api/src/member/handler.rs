use super::{
    domain::Member,
    dto::{
        CreateMemberRequest, ListMembersQuery, MemberListResponse, MemberResponse,
        UpdateMemberRequest,
    },
    error::MemberError,
};
use crate::{AppState, AuditActor};
use axum::{
    Extension, Json,
    extract::State,
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use iam_core::{PrincipalScope, RequestContext, RequestId, SnowflakeId, TenantContext};
use iam_http::{ApiJson, ApiPath, ApiQuery, Success};

pub(super) async fn list_platform(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiPath(tenant_id): ApiPath<SnowflakeId>,
    ApiQuery(query): ApiQuery<ListMembersQuery>,
) -> Result<Response, MemberError> {
    let filter = query.filter()?;
    let (members, pagination) = state
        .services
        .member
        .list_for_platform(tenant_id, filter, query.page_request())
        .await?;
    Ok(list_response(members, pagination, context.request_id))
}

pub(super) async fn get_platform(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiPath((tenant_id, member_id)): ApiPath<(SnowflakeId, SnowflakeId)>,
) -> Result<Response, MemberError> {
    let member = state
        .services
        .member
        .get_for_platform(tenant_id, member_id)
        .await?;
    Ok(single_response(member, context.request_id))
}

pub(super) async fn add_platform(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiPath(tenant_id): ApiPath<SnowflakeId>,
    ApiJson(request): ApiJson<CreateMemberRequest>,
) -> Result<Response, MemberError> {
    let actor = platform_actor(&context)?;
    let member = state
        .services
        .member
        .add_for_platform(tenant_id, request.into(), actor)
        .await?;
    let location = format!("/api/v1/tenants/{}/members/{}", member.tenant_id, member.id);
    created_response(member, context.request_id, &location)
}

pub(super) async fn update_platform(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiPath((tenant_id, member_id)): ApiPath<(SnowflakeId, SnowflakeId)>,
    ApiJson(request): ApiJson<UpdateMemberRequest>,
) -> Result<Response, MemberError> {
    let actor = platform_actor(&context)?;
    let changes = request.into_changes()?;
    let member = state
        .services
        .member
        .update_for_platform(tenant_id, member_id, changes, actor)
        .await?;
    Ok(single_response(member, context.request_id))
}

pub(super) async fn restore_platform(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
    ApiPath((tenant_id, member_id)): ApiPath<(SnowflakeId, SnowflakeId)>,
) -> Result<Response, MemberError> {
    let actor = platform_actor(&context)?;
    let member = state
        .services
        .member
        .restore_for_platform(tenant_id, member_id, actor)
        .await?;
    Ok(single_response(member, context.request_id))
}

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
        .member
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
        .member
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
        .member
        .restore_for_tenant(tenant, member_id, context.request_id)
        .await?;
    Ok(single_response(member, context.request_id))
}

fn list_response(
    members: Vec<Member>,
    pagination: iam_http::Pagination,
    request_id: RequestId,
) -> Response {
    Json(MemberListResponse {
        data: members.into_iter().map(MemberResponse::from).collect(),
        pagination,
        request_id,
    })
    .into_response()
}

fn single_response(member: Member, request_id: RequestId) -> Response {
    Json(Success {
        data: MemberResponse::from(member),
        request_id,
    })
    .into_response()
}

fn created_response(
    member: Member,
    request_id: RequestId,
    location: &str,
) -> Result<Response, MemberError> {
    let location = HeaderValue::from_str(location).map_err(|_| MemberError::Internal)?;
    let mut response = (
        StatusCode::CREATED,
        Json(Success {
            data: MemberResponse::from(member),
            request_id,
        }),
    )
        .into_response();
    response.headers_mut().insert(header::LOCATION, location);
    Ok(response)
}

fn platform_actor(context: &RequestContext) -> Result<AuditActor, MemberError> {
    AuditActor::platform_from(context).ok_or(MemberError::Unauthenticated)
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
