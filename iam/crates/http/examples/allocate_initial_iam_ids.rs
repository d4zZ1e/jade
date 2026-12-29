//! One-shot allocation provenance. Never regenerate a published migration.
use iam_http::{EPOCH_MS, RequestId, SnowflakeGenerator};
use serde_json::json;
use std::time::{SystemTime, UNIX_EPOCH};

fn main() {
    let ids = SnowflakeGenerator::new(1023).expect("dedicated allocation worker");
    let generated_at_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis();
    let rows: Vec<_> = (0..73)
        .map(|ordinal| {
            json!({
                "ordinal": ordinal,
                "id": ids.next_id().unwrap().to_string(),
                "audit_id": ids.next_id().unwrap().to_string(),
                "request_id": RequestId::now_v7().to_string(),
            })
        })
        .collect();
    println!(
        "{}",
        serde_json::to_string_pretty(&json!({
            "migration": 202612290002_i64,
            "epoch_ms": EPOCH_MS,
            "worker_id": 1023,
            "generated_at_ms": generated_at_ms,
            "rows": rows,
            "completion_audit_id": ids.next_id().unwrap().to_string(),
            "completion_request_id": RequestId::now_v7().to_string(),
        }))
        .unwrap()
    );
}
