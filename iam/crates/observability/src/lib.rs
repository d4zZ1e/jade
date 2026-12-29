//! Structured, allowlisted logging. Never format raw requests or SQL errors.
mod json;
use tracing_subscriber::{EnvFilter, fmt, layer::SubscriberExt, util::SubscriberInitExt};
#[derive(Debug, thiserror::Error)]
#[error("invalid logging configuration or subscriber already installed")]
pub struct LogError;
/// Initialize once at the composition root. All fields below are non-sensitive.
pub fn init(level: &str, json: bool, environment: &str, version: &str) -> Result<(), LogError> {
    let filter = EnvFilter::try_new(level).map_err(|_| LogError)?;
    tracing_subscriber::registry()
        .with(filter)
        .with(
            fmt::layer()
                .fmt_fields(fmt::format::JsonFields::new())
                .event_format(json::JsonEvent {
                    environment: environment.into(),
                    version: version.into(),
                    json,
                })
                .with_writer(std::io::stdout),
        )
        .try_init()
        .map_err(|_| LogError)?;
    install_panic_hook();
    tracing::info!(
        service = "iam-api",
        environment,
        version,
        event = "service.start",
        "logging initialized"
    );
    Ok(())
}
pub fn install_panic_hook() {
    std::panic::set_hook(Box::new(|info| {
        // Do not emit payload, Debug data, or a backtrace with argument values.
        if let Some(location) = info.location() {
            tracing::error!(
                event = "runtime.panic",
                file = location.file(),
                line = location.line(),
                "panic recovered or task terminated"
            );
        } else {
            tracing::error!(
                event = "runtime.panic",
                "panic recovered or task terminated"
            );
        }
    }));
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::Write,
        sync::{Arc, Mutex},
    };
    // Local writer adapter is required to capture the formatter without global IO.
    #[derive(Clone)]
    struct Buffer(Arc<Mutex<Vec<u8>>>);
    impl Write for Buffer {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    #[test]
    fn json_whitelist_metadata_and_panic_redaction() {
        let bytes = Arc::new(Mutex::new(Vec::new()));
        let output = Buffer(bytes.clone());
        let subscriber = tracing_subscriber::registry()
            .with(EnvFilter::new("info"))
            .with(
                fmt::layer()
                    .fmt_fields(fmt::format::JsonFields::new())
                    .event_format(json::JsonEvent {
                        environment: "test".into(),
                        version: "0.1.0".into(),
                        json: true,
                    })
                    .with_writer(move || output.clone()),
            );
        let previous = std::panic::take_hook();
        install_panic_hook();
        tracing::subscriber::with_default(subscriber, || {
            let span = tracing::info_span!(
                "request",
                request_id = "0190f5b2-3c4d-7e5f-8a6b-7c8d9e0f1a2b",
                route = "/roles/{id}",
                method = "GET"
            );
            span.in_scope(|| {
                tracing::info!(
                    event = "http.access",
                    status_code = 404u64,
                    duration_ms = 1u64,
                    authorization = "SECRET_SENTINEL",
                    error_code = "USER.VALIDATION_FAILED",
                    error_message = "user validation failed",
                    validation_errors = "[]",
                    stage = "user.insert",
                    error_kind = "database",
                    source_chain = "[\"sqlx.database\"]",
                    sql_state = "23505",
                    constraint = "users_username_key",
                    "request completed"
                )
            });
            tracing::info!(target:"sqlx::postgres::notice", message="SECRET_DEPENDENCY_SENTINEL");
            let _ = std::panic::catch_unwind(|| panic!("SECRET_PANIC_SENTINEL"));
            tracing::debug!(event = "filtered", "not emitted");
        });
        std::panic::set_hook(previous);
        let text = String::from_utf8(bytes.lock().unwrap().clone()).unwrap();
        assert!(!text.contains("SECRET_SENTINEL"));
        assert!(!text.contains("SECRET_PANIC_SENTINEL"));
        assert!(!text.contains("not emitted"));
        let events: Vec<serde_json::Value> = text
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(events.len(), 3);
        assert!(!text.contains("SECRET_DEPENDENCY_SENTINEL"));
        assert_eq!(events[1]["event"], "dependency.event");
        assert_eq!(events[0]["error_code"], "USER.VALIDATION_FAILED");
        assert_eq!(events[0]["error_message"], "user validation failed");
        assert_eq!(events[0]["validation_errors"], "[]");
        assert_eq!(events[0]["stage"], "user.insert");
        assert_eq!(events[0]["error_kind"], "database");
        assert_eq!(events[0]["source_chain"], "[\"sqlx.database\"]");
        assert_eq!(events[0]["sql_state"], "23505");
        assert_eq!(events[0]["constraint"], "users_username_key");
        for event in &events {
            assert_eq!(event["service"], "iam-api");
            assert_eq!(event["environment"], "test");
            assert_eq!(event["version"], "0.1.0");
            assert!(event["timestamp"].as_str().unwrap().ends_with('Z'));
        }
        assert_eq!(
            events[0]["request_id"],
            "0190f5b2-3c4d-7e5f-8a6b-7c8d9e0f1a2b"
        );
        assert_eq!(events[0]["route"], "/roles/{id}");
        assert_eq!(events[2]["event"], "runtime.panic");
    }
}
