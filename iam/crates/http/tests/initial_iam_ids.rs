use iam_http::{EPOCH_MS, RequestId, SnowflakeId};
use serde_json::Value;
use std::collections::HashSet;

#[test]
fn frozen_initialization_ids_are_valid_unique_and_have_allocation_provenance() {
    let manifest: Value =
        serde_json::from_str(include_str!("../../../seeds/initial-iam-ids.json")).unwrap();
    assert_eq!(manifest["epoch_ms"], EPOCH_MS);
    assert_eq!(manifest["worker_id"], 1023);
    let allocated_at = manifest["generated_at_ms"].as_u64().unwrap();
    let rows = manifest["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 70);
    let mut identifiers = HashSet::new();
    let mut requests = HashSet::new();
    for (ordinal, row) in rows.iter().enumerate() {
        assert_eq!(row["ordinal"].as_u64().unwrap(), ordinal as u64);
        for field in ["id", "audit_id"] {
            let id: SnowflakeId = row[field].as_str().unwrap().parse().unwrap();
            assert!(identifiers.insert(id));
            let bits = id.get() as u64;
            assert_eq!((bits >> 12) & 1023, 1023);
            let timestamp = (bits >> 22) + EPOCH_MS;
            assert!((allocated_at..=allocated_at + 1000).contains(&timestamp));
        }
        let request: RequestId = row["request_id"].as_str().unwrap().parse().unwrap();
        assert!(requests.insert(request));
    }
    assert!(
        identifiers.insert(
            manifest["completion_audit_id"]
                .as_str()
                .unwrap()
                .parse()
                .unwrap()
        )
    );
    assert!(
        requests.insert(
            manifest["completion_request_id"]
                .as_str()
                .unwrap()
                .parse()
                .unwrap()
        )
    );
    assert_eq!(identifiers.len(), 141);
    assert_eq!(requests.len(), 71);
}
