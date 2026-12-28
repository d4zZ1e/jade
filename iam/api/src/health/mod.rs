use crate::AppState;
use axum::{
    Json, Router,
    extract::{Request, State},
    http::StatusCode,
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::get,
};
use iam_http::AppError;
use std::time::Duration;
use tower_http::catch_panic::CatchPanicLayer;

pub(crate) fn router(state: AppState, https: bool) -> Router {
    Router::new()
        .route("/health/live", get(live))
        .route("/health/ready", get(ready))
        .with_state(state)
        .layer(CatchPanicLayer::custom(iam_http::panic_response))
        .layer(middleware::from_fn(move |request, next| {
            health_boundary(request, next, https)
        }))
}

async fn live() -> impl IntoResponse {
    (StatusCode::OK, Json(serde_json::json!({"status":"alive"})))
}

async fn ready(State(state): State<AppState>) -> Response {
    if !state.services.is_ready() {
        return AppError::Unavailable.into_response();
    }
    match tokio::time::timeout(
        Duration::from_millis(500),
        iam_database::health(&state.services.pool),
    )
    .await
    {
        Ok(Ok(())) => (StatusCode::OK, Json(serde_json::json!({"status":"ready"}))).into_response(),
        _ => AppError::Unavailable.into_response(),
    }
}

async fn health_boundary(request: Request, next: Next, https: bool) -> Response {
    let mut response = tokio::time::timeout(Duration::from_secs(1), next.run(request))
        .await
        .unwrap_or_else(|_| AppError::Unavailable.into_response());
    if response.status() == StatusCode::METHOD_NOT_ALLOWED {
        let allow = response.headers().get(axum::http::header::ALLOW).cloned();
        response = AppError::MethodNotAllowed.into_response();
        if let Some(allow) = allow {
            response
                .headers_mut()
                .insert(axum::http::header::ALLOW, allow);
        }
    }
    iam_http::security_headers(&mut response, https);
    response
}
