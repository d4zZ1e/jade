use crate::AppState;
use axum::{
    Extension, Json, Router,
    extract::{Request, State},
    http::StatusCode,
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::get,
};
use iam_http::AppError;
use iam_http::RequestId;
use std::time::Duration;
use tower_http::catch_panic::CatchPanicLayer;
use tracing::Instrument;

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

async fn live(Extension(request_id): Extension<RequestId>) -> impl IntoResponse {
    Json(iam_http::Success::new(
        serde_json::json!({"status":"alive"}),
        request_id,
    ))
}

async fn ready(
    State(state): State<AppState>,
    Extension(request_id): Extension<RequestId>,
) -> Response {
    if !state.services.is_ready() {
        iam_http::ErrorDetail::new("health.ready", "not_ready").record(tracing::Level::ERROR);
        return AppError::Unavailable.into_response();
    }
    match tokio::time::timeout(
        Duration::from_millis(500),
        iam_database::health(&state.services.pool),
    )
    .await
    {
        Ok(Ok(())) => Json(iam_http::Success::new(
            serde_json::json!({"status":"ready"}),
            request_id,
        ))
        .into_response(),
        _ => {
            iam_http::ErrorDetail::new("health.ready", "unavailable").record(tracing::Level::ERROR);
            AppError::Unavailable.into_response()
        }
    }
}

async fn health_boundary(mut request: Request, next: Next, https: bool) -> Response {
    let request_id = RequestId::now_v7();
    request.extensions_mut().insert(request_id);
    let span = tracing::info_span!("request", %request_id);
    async move {
        let mut response = tokio::time::timeout(Duration::from_secs(1), next.run(request))
            .await
            .unwrap_or_else(|_| {
                iam_http::ErrorDetail::new("health.timeout", "timeout")
                    .record(tracing::Level::ERROR);
                AppError::Unavailable.into_response()
            });
        if response.status() == StatusCode::METHOD_NOT_ALLOWED {
            let allow = response.headers().get(axum::http::header::ALLOW).cloned();
            response = AppError::MethodNotAllowed.into_response();
            if let Some(allow) = allow {
                response
                    .headers_mut()
                    .insert(axum::http::header::ALLOW, allow);
            }
        }
        response = iam_http::finalize_error_response(response, request_id).await;
        response
            .headers_mut()
            .insert("x-request-id", request_id.to_string().parse().unwrap());
        iam_http::security_headers(&mut response, https);
        response
    }
    .instrument(span)
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::{Body, to_bytes};
    use std::{
        io::Write,
        sync::{Arc, Mutex},
    };
    use tower::ServiceExt;

    #[derive(Clone)]
    struct LogBuffer(Arc<Mutex<Vec<u8>>>);

    impl Write for LogBuffer {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[tokio::test]
    async fn boundary_keeps_ids_headers_and_error_logs_for_panic_timeout_and_methods() {
        let bytes = Arc::new(Mutex::new(Vec::new()));
        let writer = LogBuffer(bytes.clone());
        let subscriber = tracing_subscriber::fmt()
            .json()
            .with_ansi(false)
            .with_writer(move || writer.clone())
            .finish();
        let router = Router::new()
            .route("/live", get(live))
            .route(
                "/panic",
                get(|| async {
                    panic!("health panic");
                    #[allow(unreachable_code)]
                    StatusCode::OK
                }),
            )
            .route(
                "/slow",
                get(|| async {
                    tokio::time::sleep(Duration::from_secs(5)).await;
                    StatusCode::OK
                }),
            )
            .layer(CatchPanicLayer::custom(iam_http::panic_response))
            .layer(middleware::from_fn(|request, next| {
                health_boundary(request, next, false)
            }));
        use tracing::instrument::WithSubscriber;
        async {
            for (path, method, status) in [
                ("/live", "POST", 405),
                ("/panic", "GET", 500),
                ("/slow", "GET", 503),
            ] {
                let response = router
                    .clone()
                    .oneshot(
                        axum::http::Request::builder()
                            .uri(path)
                            .method(method)
                            .header("x-request-id", "forged")
                            .body(Body::empty())
                            .unwrap(),
                    )
                    .await
                    .unwrap();
                assert_eq!(response.status().as_u16(), status);
                let request_id = response.headers()["x-request-id"]
                    .to_str()
                    .unwrap()
                    .to_owned();
                assert_ne!(request_id, "forged");
                assert_eq!(
                    request_id
                        .parse::<RequestId>()
                        .unwrap()
                        .as_uuid()
                        .get_version_num(),
                    7
                );
                if status == 405 {
                    assert!(response.headers().contains_key("allow"));
                }
                let body: serde_json::Value =
                    serde_json::from_slice(&to_bytes(response.into_body(), 65536).await.unwrap())
                        .unwrap();
                assert_eq!(body.as_object().unwrap().len(), 4);
                assert_eq!(body["request_id"], request_id);
                assert!(body["data"].is_null());
            }
        }
        .with_subscriber(subscriber)
        .await;
        let logs = String::from_utf8(bytes.lock().unwrap().clone()).unwrap();
        assert!(logs.contains("http.error.detail"));
        assert!(logs.contains("panic.recovery"));
        assert!(logs.contains("health.timeout"));
        assert_eq!(
            logs.lines()
                .filter(|line| line.contains("\"event\":\"http.error\""))
                .count(),
            3
        );
    }
}
