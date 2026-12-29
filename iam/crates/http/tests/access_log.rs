use axum::{
    body::Body,
    http::{Request, StatusCode},
    routing::get,
};
use iam_http::{DenyAll, RoutePolicy, Security};
use iam_http::{HttpOptions, policy_route, protect};
use serde_json::Value;
use std::{
    io::{self, Write},
    sync::{Arc, Mutex},
};
use tower::ServiceExt;
use tracing_subscriber::fmt::MakeWriter;

#[derive(Clone, Default)]
struct Capture(Arc<Mutex<Vec<u8>>>);

struct CaptureWriter(Arc<Mutex<Vec<u8>>>);

impl<'a> MakeWriter<'a> for Capture {
    type Writer = CaptureWriter;

    fn make_writer(&'a self) -> Self::Writer {
        CaptureWriter(self.0.clone())
    }
}

impl Write for CaptureWriter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Capture {
    fn contents(&self) -> String {
        String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
    }
}

#[tokio::test]
async fn records_one_final_template_event_without_query() {
    let capture = Capture::default();
    let subscriber = tracing_subscriber::fmt()
        .json()
        .with_ansi(false)
        .with_max_level(tracing::Level::INFO)
        .with_writer(capture.clone())
        .finish();
    tracing::subscriber::set_global_default(subscriber).unwrap();

    let router = protect(
        iam_http::PolicyRouter::new().route(
            "/items/{id}",
            policy_route(
                get(|| async { StatusCode::REQUEST_TIMEOUT }),
                Arc::new(Security::new(DenyAll)),
                RoutePolicy::Public,
                "",
            ),
        ),
        HttpOptions::default(),
    )
    .unwrap();

    let secret = concat!("forbidden", "-token");
    let response = router
        .oneshot(
            Request::builder()
                .uri(format!("/items/42?access_token={secret}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::GATEWAY_TIMEOUT);
    let request_id = response.headers()["x-request-id"]
        .to_str()
        .unwrap()
        .to_owned();

    let logs = capture.contents();
    assert!(!logs.contains(secret));
    let events: Vec<Value> = logs
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let access: Vec<&Value> = events
        .iter()
        .filter(|event| {
            event.pointer("/fields/event").and_then(Value::as_str) == Some("http.access")
        })
        .collect();
    assert_eq!(access.len(), 1);
    let access = access[0];
    assert_eq!(access["fields"]["status_code"], 504);
    assert!(access["fields"]["duration_ms"].is_u64());
    assert_eq!(access["span"]["route"], "/items/{id}");
    assert_eq!(access["span"]["method"], "GET");
    assert_eq!(access["span"]["request_id"], request_id);

    let errors: Vec<&Value> = events
        .iter()
        .filter(|event| {
            event.pointer("/fields/event").and_then(Value::as_str) == Some("http.error")
        })
        .collect();
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0]["fields"]["status_code"], 504);
    assert_eq!(errors[0]["fields"]["error_code"], "COMMON.TIMEOUT");
    assert_eq!(errors[0]["fields"]["error_message"], "request timed out");
    assert_eq!(errors[0]["fields"]["request_id"], request_id);

    let router = protect(
        iam_http::PolicyRouter::new().route(
            "/validate",
            policy_route(
                get(|| async {
                    iam_http::AppError::Validation(vec![iam_http::FieldError {
                        field: "password".into(),
                        code: "INVALID_LENGTH".into(),
                        message: "Password must be 12-128 UTF-8 bytes".into(),
                    }])
                }),
                Arc::new(Security::new(DenyAll)),
                RoutePolicy::Public,
                "",
            ),
        ),
        HttpOptions::default(),
    )
    .unwrap();
    let response = router
        .oneshot(
            Request::builder()
                .uri("/validate?password=SECRET_PASSWORD_SENTINEL")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let request_id = response.headers()["x-request-id"]
        .to_str()
        .unwrap()
        .to_owned();
    let bytes = axum::body::to_bytes(response.into_body(), 65536)
        .await
        .unwrap();
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(body.as_object().unwrap().len(), 4);
    assert!(body.get("errors").is_none());
    let logs = capture.contents();
    assert!(!logs.contains("SECRET_PASSWORD_SENTINEL"));
    let event = logs
        .lines()
        .map(|line| serde_json::from_str::<Value>(line).unwrap())
        .find(|event| {
            event["fields"]["event"] == "http.error" && event["fields"]["request_id"] == request_id
        })
        .unwrap();
    assert_eq!(event["level"], "WARN");
    let validation: Value =
        serde_json::from_str(event["fields"]["validation_errors"].as_str().unwrap()).unwrap();
    assert_eq!(validation[0]["field"], "password");
    assert_eq!(validation[0]["code"], "INVALID_LENGTH");
    assert_eq!(
        validation[0]["message"],
        "Password must be 12-128 UTF-8 bytes"
    );
}
