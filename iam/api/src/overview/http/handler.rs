use super::{dto::TenantOverviewResponse, error::OverviewError};
use crate::AppState;
use axum::{
    Extension, Json,
    extract::State,
    response::{IntoResponse, Response},
};
use iam_http::{PrincipalScope, RequestContext, Success, TenantContext};

pub(super) async fn overview(
    State(state): State<AppState>,
    Extension(context): Extension<RequestContext>,
) -> Result<Response, OverviewError> {
    let tenant = tenant_context(&context)?;
    let overview = state.services.overview.get_for_tenant(tenant).await?;
    Ok(Json(Success::new(
        TenantOverviewResponse::from(overview),
        context.request_id,
    ))
    .into_response())
}

fn tenant_context(context: &RequestContext) -> Result<&TenantContext, OverviewError> {
    let principal = context
        .principal
        .as_ref()
        .ok_or(OverviewError::TenantAccessDenied)?;
    if principal.scope() != PrincipalScope::Tenant {
        return Err(OverviewError::TenantAccessDenied);
    }
    principal.tenant().ok_or(OverviewError::TenantAccessDenied)
}
