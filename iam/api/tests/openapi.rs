#[test]
fn openapi_matches_registered_routes_and_policies() {
    let doc: serde_json::Value = serde_json::from_str(include_str!("../openapi.yaml")).unwrap();
    assert_eq!(doc["openapi"], "3.1.0");
    let paths = doc["paths"].as_object().unwrap();
    let routes = [
        ("/health/live", "get", "Public"),
        ("/health/ready", "get", "Public"),
    ];
    assert_eq!(paths.len(), routes.len());
    for (path, method, policy) in routes {
        assert_eq!(doc["paths"][path][method]["x-route-policy"], *policy);
        assert_eq!(
            doc["paths"][path][method]["security"],
            serde_json::json!([])
        );
    }
    assert_eq!(
        doc["components"]["schemas"]["SnowflakeId"]["type"],
        "string"
    );
    assert!(
        !doc["components"]["schemas"]["HealthProblem"]["required"]
            .as_array()
            .unwrap()
            .contains(&serde_json::json!("request_id"))
    );
}
