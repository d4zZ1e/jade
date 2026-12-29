use serde::Serialize;
#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum Status {
    Active,
}
struct CredentialRow {
    id: iam_http::SnowflakeId,
    password: String,
}
#[derive(Serialize)]
struct ResponseDto {
    id: iam_http::SnowflakeId,
    created_at: chrono::DateTime<chrono::Utc>,
    status: Status,
}
#[test]
fn dto_is_separate_from_credentials_and_preserves_wire_types() {
    let row = CredentialRow {
        id: "9007199254740993".parse().unwrap(),
        password: "SECRET_SENTINEL".into(),
    };
    let dto = ResponseDto {
        id: row.id,
        created_at: "2026-01-01T00:00:00Z".parse().unwrap(),
        status: Status::Active,
    };
    let value = serde_json::to_value(dto).unwrap();
    assert_eq!(value["id"], "9007199254740993");
    assert_eq!(value["created_at"], "2026-01-01T00:00:00Z");
    assert_eq!(value["status"], "active");
    assert!(!value.to_string().contains(&row.password));
    assert!(value.get("password").is_none());
}
