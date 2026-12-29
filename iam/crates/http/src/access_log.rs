use crate::AppError;
use crate::context::RequestContext;
use axum::{
    extract::Request,
    middleware::Next,
    response::{IntoResponse, Response},
};

/// Records one access event after the inner error and recovery layers finish.
///
/// This middleware is installed inside the request envelope so request_id,
/// method, route, and verified identity fields come from its request span.
pub(crate) async fn middleware(request: Request, next: Next) -> Response {
    let Some(started_at) = request
        .extensions()
        .get::<RequestContext>()
        .map(|context| context.started_at)
    else {
        return AppError::Internal.into_response();
    };

    let response = next.run(request).await;
    let status_code = response.status().as_u16();
    let duration_ms = started_at.elapsed().as_millis() as u64;

    tracing::info!(
        event = "http.access",
        status_code,
        duration_ms,
        "request completed"
    );

    response
}
