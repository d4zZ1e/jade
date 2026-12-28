use axum::{
    body::Body,
    http::{Request, StatusCode},
    routing::get,
};
use iam_core::{DenyAll, RoutePolicy, Security, SnowflakeGenerator};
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
        Arc::new(SnowflakeGenerator::new(8).unwrap()),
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
}
