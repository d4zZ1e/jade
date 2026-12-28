use serde_json::Value;

fn openapi() -> Value {
    serde_json::from_str(include_str!("../openapi.yaml")).unwrap()
}

fn object_keys(value: &Value) -> Vec<&str> {
    let mut keys: Vec<&str> = value
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    keys
}

#[test]
fn openapi_matches_registered_routes_and_policies() {
    let doc = openapi();
    assert_eq!(doc["openapi"], "3.1.0");
    let paths = doc["paths"].as_object().unwrap();
    let routes = [
        ("/health/live", "get", "Public", None),
        ("/health/ready", "get", "Public", None),
        (
            "/api/v1/users",
            "get",
            "Platform",
            Some("platform.users.read"),
        ),
        (
            "/api/v1/users",
            "post",
            "Platform",
            Some("platform.users.write"),
        ),
        (
            "/api/v1/users/{user_id}",
            "get",
            "Platform",
            Some("platform.users.read"),
        ),
        (
            "/api/v1/users/{user_id}",
            "patch",
            "Platform",
            Some("platform.users.write"),
        ),
        (
            "/api/v1/users/{user_id}/credentials/password",
            "get",
            "Platform",
            Some("platform.credentials.read"),
        ),
        (
            "/api/v1/users/{user_id}/credentials/password",
            "put",
            "Platform",
            Some("platform.credentials.write"),
        ),
        (
            "/api/v1/users/{user_id}/credentials/password",
            "delete",
            "Platform",
            Some("platform.credentials.write"),
        ),
    ];
    let operation_count: usize = paths
        .values()
        .map(|methods| methods.as_object().unwrap().len())
        .sum();
    assert_eq!(paths.len(), 5);
    assert_eq!(operation_count, routes.len());
    for (path, method, policy, permission) in routes {
        let operation = &doc["paths"][path][method];
        assert!(operation.is_object(), "missing {method} {path}");
        assert_eq!(operation["x-route-policy"], *policy);
        match permission {
            Some(permission) => {
                assert_eq!(operation["x-permission"], permission);
                assert_eq!(
                    operation["security"],
                    serde_json::json!([{ "BearerAuth": [] }])
                );
            }
            None => {
                assert!(operation.get("x-permission").is_none());
                assert_eq!(operation["security"], serde_json::json!([]));
            }
        }
    }
    assert_eq!(
        doc["components"]["securitySchemes"]["BearerAuth"]["scheme"],
        "bearer"
    );
}

#[test]
fn openapi_user_contract_excludes_credentials() {
    let doc = openapi();
    let schemas = &doc["components"]["schemas"];
    assert_eq!(schemas["SnowflakeId"]["type"], "string");
    assert_eq!(
        object_keys(&schemas["User"]["properties"]),
        vec![
            "created_at",
            "display_name",
            "email",
            "id",
            "status",
            "updated_at",
            "username",
        ]
    );
    assert_eq!(schemas["User"]["additionalProperties"], false);
    assert_eq!(
        schemas["User"]["required"],
        serde_json::json!([
            "id",
            "username",
            "email",
            "display_name",
            "status",
            "created_at",
            "updated_at"
        ])
    );
    let create = &schemas["CreateUserRequest"];
    assert_eq!(
        object_keys(&create["properties"]),
        vec!["display_name", "email", "username"]
    );
    assert_eq!(create["required"], serde_json::json!(["username", "email"]));
    assert_eq!(create["additionalProperties"], false);
    let update = &schemas["UpdateUserRequest"];
    assert_eq!(
        object_keys(&update["properties"]),
        vec!["display_name", "email", "status"]
    );
    assert_eq!(update["additionalProperties"], false);
    assert!(update.get("required").is_none());
    assert!(
        update["properties"]["display_name"]["type"]
            .as_array()
            .unwrap()
            .contains(&serde_json::json!("null"))
    );
    assert_eq!(update["properties"]["email"]["type"], "string");
    let pagination = &schemas["Pagination"];
    assert_eq!(
        object_keys(&pagination["properties"]),
        vec!["has_next", "page", "page_size", "total", "total_pages"]
    );
    assert_eq!(
        schemas["User"]["properties"]["status"]["$ref"],
        "#/components/schemas/UserStatus"
    );
}

#[test]
fn openapi_credential_contract_is_metadata_only() {
    let doc = openapi();
    let schemas = &doc["components"]["schemas"];
    let properties = schemas["SetCredentialRequest"]["properties"]
        .as_object()
        .unwrap();
    assert_eq!(properties.len(), 1);
    let field = properties.values().next().unwrap();
    assert_eq!(field["type"], "string");
    assert_eq!(field["writeOnly"], true);
    assert_eq!(field["x-minUtf8Bytes"], 12);
    assert_eq!(field["x-maxUtf8Bytes"], 128);
    assert_eq!(
        schemas["SetCredentialRequest"]["required"],
        serde_json::json!(["password"])
    );
    assert_eq!(
        schemas["SetCredentialRequest"]["additionalProperties"],
        false
    );
    let metadata = &schemas["CredentialMetadata"];
    assert_eq!(
        object_keys(&metadata["properties"]),
        vec![
            "created_at",
            "credential_type",
            "id",
            "updated_at",
            "user_id",
        ]
    );
    assert_eq!(metadata["additionalProperties"], false);
    assert_eq!(
        schemas["CredentialMetadataSuccess"]["properties"]["data"]["$ref"],
        "#/components/schemas/CredentialMetadata"
    );
    assert!(schemas.get("Credential").is_none());
    assert!(schemas.get("CredentialVerifier").is_none());
}

#[test]
fn openapi_problem_and_health_contracts() {
    let doc = openapi();
    let schemas = &doc["components"]["schemas"];
    assert!(
        !schemas["HealthProblem"]["required"]
            .as_array()
            .unwrap()
            .contains(&serde_json::json!("request_id"))
    );
    assert!(
        schemas["Problem"]["required"]
            .as_array()
            .unwrap()
            .contains(&serde_json::json!("request_id"))
    );
    assert_eq!(schemas["Problem"]["additionalProperties"], false);
    assert_eq!(schemas["FieldError"]["additionalProperties"], false);
    assert_eq!(schemas["Health"]["additionalProperties"], false);
    let delete = &doc["paths"]["/api/v1/users/{user_id}/credentials/password"]["delete"];
    assert!(delete["responses"].get("204").is_some());
    assert!(delete["responses"]["204"].get("content").is_none());
    let put = &doc["paths"]["/api/v1/users/{user_id}/credentials/password"]["put"];
    assert!(put["responses"].get("201").is_some());
    assert!(put["responses"].get("200").is_some());
    let create = &doc["paths"]["/api/v1/users"]["post"];
    assert!(create["responses"].get("201").is_some());
    assert!(create["responses"]["201"].get("headers").is_some());
    assert!(
        doc["paths"]["/api/v1/users/{user_id}"]
            .get("delete")
            .is_none()
    );
}

#[test]
fn openapi_request_id_is_canonical_uuid_v7() {
    let doc = openapi();
    let schemas = &doc["components"]["schemas"];
    let request_id = &schemas["RequestId"];
    assert_eq!(request_id["type"], "string");
    assert_eq!(request_id["format"], "uuid");
    assert_eq!(
        request_id["pattern"],
        "^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$"
    );
    for schema in [
        "Problem",
        "UserSuccess",
        "UserListSuccess",
        "CredentialMetadataSuccess",
    ] {
        assert_eq!(
            schemas[schema]["properties"]["request_id"]["$ref"], "#/components/schemas/RequestId",
            "{schema}"
        );
    }
    assert_eq!(
        schemas["User"]["properties"]["id"]["$ref"],
        "#/components/schemas/SnowflakeId"
    );
}
