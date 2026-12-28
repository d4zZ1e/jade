use crate::{auth::JwtSecurityBackend, state::AppState};
use axum::Router;
use iam_core::{Security, SecurityBackend};
use iam_http::{AppError, HttpOptions, PolicyRouter};
use std::sync::Arc;

pub fn build_router(state: AppState, options: HttpOptions) -> Result<Router, AppError> {
    let backend = JwtSecurityBackend::new(
        state.services.auth.clone(),
        state.services.user.clone(),
        state.services.member.clone(),
    );
    build_router_with_security(state, options, Arc::new(Security::new(backend)))
}

pub fn build_router_with_security<B: SecurityBackend>(
    state: AppState,
    options: HttpOptions,
    security: Arc<Security<B>>,
) -> Result<Router, AppError> {
    let https = options.https;
    let business = PolicyRouter::new();
    let business = crate::auth::routes(business, state.clone(), security.clone());
    let business = crate::user::routes(business, state.clone(), security.clone());
    let business = crate::tenant::routes(business, state.clone(), security.clone());
    let business = crate::member::routes(business, state.clone(), security.clone());
    let business = crate::credential::routes(business, state.clone(), security);
    let business = iam_http::protect(business, options)?;
    Ok(business.merge(crate::health::router(state, https)))
}
