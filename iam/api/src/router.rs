use crate::state::AppState;
use axum::Router;
use iam_http::{AppError, HttpOptions};

pub fn build_router(state: AppState, options: HttpOptions) -> Result<Router, AppError> {
    let https = options.https;
    let business = iam_http::protect(
        iam_http::PolicyRouter::new(),
        state.services.ids.clone(),
        options,
    )?;
    Ok(business.merge(crate::health::router(state, https)))
}
