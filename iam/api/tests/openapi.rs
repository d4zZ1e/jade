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

fn references(operation: &Value, name: &str) -> bool {
    operation["parameters"].as_array().is_some_and(|items| {
        items.iter().any(|item| {
            item.get("$ref")
                == Some(&serde_json::json!(format!(
                    "#/components/parameters/{name}"
                )))
        })
    })
}

#[test]
fn openapi_matches_registered_routes_and_policies() {
    let doc = openapi();
    assert_eq!(doc["openapi"], "3.1.0");
    let paths = doc["paths"].as_object().unwrap();
    let routes = [
        ("/health/live", "get", "Public", None),
        ("/health/ready", "get", "Public", None),
        ("/api/v1/auth/login", "post", "Public", None),
        ("/api/v1/auth/refresh", "post", "Public", None),
        ("/api/v1/auth/switch-tenant", "post", "Authenticated", None),
        (
            "/api/v1/users",
            "get",
            "Platform",
            Some("platform:user:read"),
        ),
        (
            "/api/v1/users",
            "post",
            "Platform",
            Some("platform:user:create"),
        ),
        (
            "/api/v1/users/{user_id}",
            "get",
            "Platform",
            Some("platform:user:read"),
        ),
        (
            "/api/v1/users/{user_id}",
            "patch",
            "Platform",
            Some("platform:user:update"),
        ),
        (
            "/api/v1/users/{user_id}/credentials/password",
            "get",
            "Platform",
            Some("platform:credential:read"),
        ),
        (
            "/api/v1/users/{user_id}/credentials/password",
            "put",
            "Platform",
            Some("platform:credential:write"),
        ),
        (
            "/api/v1/users/{user_id}/credentials/password",
            "delete",
            "Platform",
            Some("platform:credential:write"),
        ),
        (
            "/api/v1/tenants",
            "get",
            "Platform",
            Some("platform:tenant:read"),
        ),
        (
            "/api/v1/tenants",
            "post",
            "Platform",
            Some("platform:tenant:create"),
        ),
        (
            "/api/v1/tenants/{tenant_id}",
            "get",
            "Platform",
            Some("platform:tenant:read"),
        ),
        (
            "/api/v1/tenants/{tenant_id}",
            "patch",
            "Platform",
            Some("platform:tenant:update"),
        ),
        (
            "/api/v1/tenant/members",
            "get",
            "Tenant",
            Some("iam:member:read"),
        ),
        (
            "/api/v1/tenant/members",
            "post",
            "Tenant",
            Some("iam:member:write"),
        ),
        (
            "/api/v1/tenant/members/{member_id}",
            "get",
            "Tenant",
            Some("iam:member:read"),
        ),
        (
            "/api/v1/tenant/members/{member_id}",
            "patch",
            "Tenant",
            Some("iam:member:write"),
        ),
        (
            "/api/v1/tenant/members/{member_id}/restore",
            "post",
            "Tenant",
            Some("iam:member:write"),
        ),
        (
            "/api/v1/tenant/permissions",
            "get",
            "Tenant",
            Some("iam:permission:read"),
        ),
        (
            "/api/v1/tenant/overview",
            "get",
            "Tenant",
            Some("iam:overview:read"),
        ),
        (
            "/api/v1/tenant/roles",
            "get",
            "Tenant",
            Some("iam:role:read"),
        ),
        (
            "/api/v1/tenant/roles",
            "post",
            "Tenant",
            Some("iam:role:create"),
        ),
        (
            "/api/v1/tenant/roles/{role_id}",
            "get",
            "Tenant",
            Some("iam:role:read"),
        ),
        (
            "/api/v1/tenant/roles/{role_id}",
            "patch",
            "Tenant",
            Some("iam:role:update"),
        ),
        (
            "/api/v1/tenant/roles/{role_id}",
            "delete",
            "Tenant",
            Some("iam:role:delete"),
        ),
        (
            "/api/v1/tenant/roles/{role_id}/permissions",
            "get",
            "Tenant",
            Some("iam:permission:read"),
        ),
        (
            "/api/v1/tenant/roles/{role_id}/permissions",
            "post",
            "Tenant",
            Some("iam:permission:grant"),
        ),
        (
            "/api/v1/tenant/roles/{role_id}/permissions/{permission_id}",
            "delete",
            "Tenant",
            Some("iam:permission:revoke"),
        ),
        (
            "/api/v1/tenant/members/{member_id}/roles",
            "get",
            "Tenant",
            Some("iam:role:read"),
        ),
        (
            "/api/v1/tenant/members/{member_id}/roles/{role_id}",
            "put",
            "Tenant",
            Some("iam:role:assign"),
        ),
        (
            "/api/v1/tenant/members/{member_id}/roles/{role_id}",
            "delete",
            "Tenant",
            Some("iam:role:assign"),
        ),
        (
            "/api/v1/platform/resources",
            "get",
            "Platform",
            Some("platform:resource:read"),
        ),
        (
            "/api/v1/platform/permissions",
            "get",
            "Platform",
            Some("platform:permission:read"),
        ),
        (
            "/api/v1/platform/roles",
            "get",
            "Platform",
            Some("platform:role:read"),
        ),
        (
            "/api/v1/platform/roles",
            "post",
            "Platform",
            Some("platform:role:create"),
        ),
        (
            "/api/v1/platform/roles/{role_id}",
            "get",
            "Platform",
            Some("platform:role:read"),
        ),
        (
            "/api/v1/platform/roles/{role_id}",
            "patch",
            "Platform",
            Some("platform:role:update"),
        ),
        (
            "/api/v1/platform/roles/{role_id}",
            "delete",
            "Platform",
            Some("platform:role:delete"),
        ),
        (
            "/api/v1/platform/roles/{role_id}/permissions",
            "get",
            "Platform",
            Some("platform:permission:read"),
        ),
        (
            "/api/v1/platform/roles/{role_id}/permissions",
            "post",
            "Platform",
            Some("platform:permission:grant"),
        ),
        (
            "/api/v1/platform/roles/{role_id}/permissions/{permission_id}",
            "delete",
            "Platform",
            Some("platform:permission:revoke"),
        ),
        (
            "/api/v1/platform/users/{user_id}/roles",
            "get",
            "Platform",
            Some("platform:role:read"),
        ),
        (
            "/api/v1/platform/users/{user_id}/roles/{role_id}",
            "put",
            "Platform",
            Some("platform:role:assign"),
        ),
        (
            "/api/v1/platform/users/{user_id}/roles/{role_id}",
            "delete",
            "Platform",
            Some("platform:role:assign"),
        ),
    ];
    let operation_count: usize = paths
        .values()
        .map(|methods| methods.as_object().unwrap().len())
        .sum();
    assert_eq!(paths.len(), 29);
    assert_eq!(operation_count, routes.len());
    for (path, method, policy, permission) in routes {
        let operation = &doc["paths"][path][method];
        assert!(operation.is_object(), "missing {method} {path}");
        assert_eq!(operation["x-route-policy"], *policy);
        if policy == "Public" {
            assert_eq!(operation["security"], serde_json::json!([]));
        } else {
            assert_eq!(
                operation["security"],
                serde_json::json!([{ "BearerAuth": [] }])
            );
        }
        match permission {
            Some(permission) => assert_eq!(operation["x-permission"], permission),
            None => assert!(operation.get("x-permission").is_none()),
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
fn openapi_unified_envelopes_cover_all_operations() {
    let doc = openapi();
    let schemas = &doc["components"]["schemas"];
    for removed in ["Problem", "HealthProblem", "FieldError"] {
        assert!(schemas.get(removed).is_none());
    }
    assert_eq!(
        object_keys(&schemas["ErrorEnvelope"]["properties"]),
        vec!["code", "data", "message", "request_id"]
    );
    assert_eq!(
        schemas["ErrorEnvelope"]["properties"]["data"]["type"],
        "null"
    );
    for (name, schema) in schemas.as_object().unwrap() {
        if name.ends_with("Success") {
            assert_eq!(schema["properties"]["code"]["const"], 200, "{name}");
            assert_eq!(
                schema["properties"]["message"]["const"], "success",
                "{name}"
            );
        }
    }
    for methods in doc["paths"].as_object().unwrap().values() {
        for operation in methods.as_object().unwrap().values() {
            assert!(operation["responses"].get("200").is_some());
            for removed in ["201", "202", "204"] {
                assert!(operation["responses"].get(removed).is_none());
            }
        }
    }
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
        "ErrorEnvelope",
        "LoginSuccess",
        "RefreshSuccess",
        "SwitchTenantSuccess",
        "UserSuccess",
        "UserListSuccess",
        "CredentialMetadataSuccess",
        "TenantSuccess",
        "TenantListSuccess",
        "TenantOverviewSuccess",
        "MemberSuccess",
        "MemberListSuccess",
        "ResourceSuccess",
        "PermissionSuccess",
        "RoleSuccess",
        "ResourceListSuccess",
        "PermissionListSuccess",
        "RoleListSuccess",
        "PermissionArraySuccess",
        "RoleArraySuccess",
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

#[test]
fn openapi_tenant_overview_contract_exposes_scoped_statistics() {
    let doc = openapi();
    let schemas = &doc["components"]["schemas"];
    let overview = &schemas["TenantOverview"];
    assert_eq!(
        object_keys(&overview["properties"]),
        vec![
            "active_member_count",
            "active_role_count",
            "available_permission_count",
            "code",
            "created_at",
            "custom_role_count",
            "disabled_member_count",
            "disabled_role_count",
            "member_count",
            "member_role_assignment_count",
            "name",
            "removed_member_count",
            "role_count",
            "role_permission_grant_count",
            "runtime_seconds",
            "status",
            "system_role_count",
            "tenant_id",
            "updated_at",
        ]
    );
    assert_eq!(overview["additionalProperties"], false);
    assert_eq!(
        overview["required"],
        serde_json::json!([
            "tenant_id",
            "code",
            "name",
            "status",
            "created_at",
            "updated_at",
            "runtime_seconds",
            "member_count",
            "active_member_count",
            "disabled_member_count",
            "removed_member_count",
            "role_count",
            "active_role_count",
            "disabled_role_count",
            "system_role_count",
            "custom_role_count",
            "available_permission_count",
            "member_role_assignment_count",
            "role_permission_grant_count"
        ])
    );
    assert_eq!(
        schemas["TenantOverviewSuccess"]["properties"]["data"]["$ref"],
        "#/components/schemas/TenantOverview"
    );
    assert_eq!(
        doc["paths"]["/api/v1/tenant/overview"]["get"]["x-permission"],
        "iam:overview:read"
    );
}

#[test]
fn openapi_authentication_contract_is_public_and_write_only() {
    let doc = openapi();
    let schemas = &doc["components"]["schemas"];
    let login = &doc["paths"]["/api/v1/auth/login"]["post"];
    let refresh = &doc["paths"]["/api/v1/auth/refresh"]["post"];
    let switch = &doc["paths"]["/api/v1/auth/switch-tenant"]["post"];

    for operation in [login, refresh] {
        assert_eq!(operation["security"], serde_json::json!([]));
        assert_eq!(operation["x-route-policy"], "Public");
        assert!(operation.get("x-permission").is_none());
        assert!(operation.get("parameters").is_none());
        for status in ["200", "400", "401", "429", "500", "503"] {
            assert!(
                operation["responses"].get(status).is_some(),
                "missing {status} response"
            );
        }
        assert_eq!(
            operation["responses"]["200"]["headers"]["Cache-Control"]["schema"]["enum"],
            serde_json::json!(["no-store"])
        );
    }
    assert_eq!(
        login["responses"]["401"]["$ref"],
        "#/components/responses/InvalidCredentials"
    );
    assert_eq!(
        refresh["responses"]["401"]["$ref"],
        "#/components/responses/InvalidRefreshToken"
    );

    for response in ["Unauthorized", "InvalidCredentials", "InvalidRefreshToken"] {
        assert_eq!(
            doc["components"]["responses"][response]["headers"]["WWW-Authenticate"]["schema"]["enum"],
            serde_json::json!(["Bearer"]),
            "{response}"
        );
    }
    assert_eq!(
        doc["components"]["responses"]["TooManyRequests"]["headers"]["Retry-After"]["schema"]["minimum"],
        1
    );
    assert_eq!(
        doc["components"]["responses"]["TooManyRequests"]["headers"]["Retry-After"]["schema"]["maximum"],
        60
    );

    let login_request = &schemas["LoginRequest"];
    assert_eq!(
        object_keys(&login_request["properties"]),
        vec!["password", "username"]
    );
    assert_eq!(
        login_request["required"],
        serde_json::json!(["username", "password"])
    );
    assert!(login_request["properties"].get("tenant_id").is_none());
    assert_eq!(login_request["additionalProperties"], false);
    assert_eq!(login_request["properties"]["password"]["writeOnly"], true);
    assert!(
        login_request["properties"]["password"]
            .get("minLength")
            .is_none()
    );

    let refresh_request = &schemas["RefreshRequest"];
    assert_eq!(
        object_keys(&refresh_request["properties"]),
        vec!["refresh_token"]
    );
    assert_eq!(
        refresh_request["required"],
        serde_json::json!(["refresh_token"])
    );
    assert_eq!(refresh_request["additionalProperties"], false);
    assert_eq!(
        refresh_request["properties"]["refresh_token"]["writeOnly"],
        true
    );

    let login_response = &schemas["LoginResponse"];
    assert_eq!(
        object_keys(&login_response["properties"]),
        vec![
            "access_token",
            "defaultWorkspaceId",
            "expires_in",
            "permissions",
            "refresh_expires_in",
            "refresh_token",
            "token_type",
            "user",
            "workspaces",
        ]
    );
    assert_eq!(login_response["additionalProperties"], false);
    assert_eq!(
        login_response["properties"]["token_type"]["enum"],
        serde_json::json!(["Bearer"])
    );
    assert_eq!(
        login_response["properties"]["expires_in"]["enum"],
        serde_json::json!([86400])
    );
    assert_eq!(
        login_response["properties"]["refresh_expires_in"]["enum"],
        serde_json::json!([1296000])
    );
    assert_eq!(
        login_response["required"],
        serde_json::json!([
            "token_type",
            "access_token",
            "expires_in",
            "refresh_token",
            "refresh_expires_in",
            "user",
            "workspaces",
            "defaultWorkspaceId",
            "permissions"
        ])
    );
    assert_eq!(
        login_response["properties"]["permissions"]["type"],
        serde_json::json!("array")
    );
    assert_eq!(
        login_response["properties"]["permissions"]["items"]["type"],
        serde_json::json!("string")
    );
    assert_eq!(
        login_response["properties"]["user"]["$ref"],
        "#/components/schemas/WorkspaceUser"
    );
    assert_eq!(
        login_response["properties"]["workspaces"]["items"]["$ref"],
        "#/components/schemas/Workspace"
    );
    assert_eq!(
        login_response["properties"]["defaultWorkspaceId"]["type"],
        serde_json::json!(["string", "null"])
    );

    let workspace_user = &schemas["WorkspaceUser"];
    assert_eq!(
        object_keys(&workspace_user["properties"]),
        vec!["id", "name"]
    );
    assert_eq!(
        workspace_user["required"],
        serde_json::json!(["id", "name"])
    );
    assert_eq!(workspace_user["additionalProperties"], false);
    assert_eq!(
        workspace_user["properties"]["id"]["$ref"],
        "#/components/schemas/SnowflakeId"
    );

    let workspace = &schemas["Workspace"];
    assert_eq!(
        object_keys(&workspace["properties"]),
        vec!["id", "name", "scope", "tenantId"]
    );
    assert_eq!(
        workspace["required"],
        serde_json::json!(["id", "scope", "name"])
    );
    assert_eq!(workspace["additionalProperties"], false);
    assert_eq!(
        workspace["properties"]["scope"]["enum"],
        serde_json::json!(["PLATFORM", "TENANT"])
    );
    assert_eq!(
        workspace["properties"]["tenantId"]["$ref"],
        "#/components/schemas/SnowflakeId"
    );

    assert_eq!(switch["x-route-policy"], "Authenticated");
    assert!(switch.get("x-permission").is_none());
    assert_eq!(switch["security"], serde_json::json!([{"BearerAuth": []}]));
    assert_eq!(
        switch["requestBody"]["content"]["application/json"]["schema"]["$ref"],
        "#/components/schemas/SwitchTenantRequest"
    );
    for status in ["200", "400", "401", "403", "429", "500", "503"] {
        assert!(
            switch["responses"].get(status).is_some(),
            "missing {status} switch response"
        );
    }
    assert_eq!(
        switch["responses"]["200"]["content"]["application/json"]["schema"]["$ref"],
        "#/components/schemas/SwitchTenantSuccess"
    );
    let switch_request = &schemas["SwitchTenantRequest"];
    assert_eq!(
        object_keys(&switch_request["properties"]),
        vec!["tenant_id"]
    );
    assert_eq!(switch_request["required"], serde_json::json!(["tenant_id"]));
    assert_eq!(switch_request["additionalProperties"], false);
    assert_eq!(
        schemas["SwitchTenantSuccess"]["properties"]["data"]["$ref"],
        "#/components/schemas/LoginResponse"
    );

    let refresh_response = &schemas["RefreshResponse"];
    assert_eq!(
        object_keys(&refresh_response["properties"]),
        vec!["access_token", "expires_in", "token_type"]
    );
    assert_eq!(refresh_response["additionalProperties"], false);
    for schema in ["LoginSuccess", "RefreshSuccess", "SwitchTenantSuccess"] {
        assert_eq!(
            object_keys(&schemas[schema]["properties"]),
            vec!["code", "data", "message", "request_id"]
        );
        assert_eq!(schemas[schema]["additionalProperties"], false);
    }
    assert_eq!(
        object_keys(&doc["components"]["securitySchemes"]),
        vec!["BearerAuth"]
    );
}

#[test]
fn openapi_tenant_and_member_contracts_are_whitelisted_and_explicit() {
    let doc = openapi();
    let schemas = &doc["components"]["schemas"];

    assert_eq!(
        schemas["TenantStatus"]["enum"],
        serde_json::json!(["active", "disabled"])
    );
    assert_eq!(
        schemas["MemberStatus"]["enum"],
        serde_json::json!(["active", "disabled", "removed"])
    );

    let tenant = &schemas["Tenant"];
    assert_eq!(
        object_keys(&tenant["properties"]),
        vec!["code", "created_at", "id", "name", "status", "updated_at"]
    );
    assert_eq!(tenant["additionalProperties"], false);
    assert_eq!(
        tenant["required"],
        serde_json::json!(["id", "code", "name", "status", "created_at", "updated_at"])
    );
    let create_tenant = &schemas["CreateTenantRequest"];
    assert_eq!(
        object_keys(&create_tenant["properties"]),
        vec!["code", "name"]
    );
    assert_eq!(
        create_tenant["required"],
        serde_json::json!(["code", "name"])
    );
    assert_eq!(create_tenant["additionalProperties"], false);
    let update_tenant = &schemas["UpdateTenantRequest"];
    assert_eq!(
        object_keys(&update_tenant["properties"]),
        vec!["name", "status"]
    );
    assert_eq!(update_tenant["additionalProperties"], false);
    assert_eq!(update_tenant["properties"]["name"]["type"], "string");
    assert_eq!(
        update_tenant["properties"]["status"]["$ref"],
        "#/components/schemas/TenantStatus"
    );
    assert!(update_tenant["properties"].get("code").is_none());
    assert_eq!(
        schemas["TenantSuccess"]["properties"]["data"]["$ref"],
        "#/components/schemas/Tenant"
    );
    assert_eq!(
        schemas["TenantListSuccess"]["properties"]["data"]["items"]["$ref"],
        "#/components/schemas/Tenant"
    );

    let member = &schemas["Member"];
    assert_eq!(
        object_keys(&member["properties"]),
        vec![
            "created_at",
            "id",
            "status",
            "tenant_id",
            "updated_at",
            "user_id"
        ]
    );
    assert_eq!(member["additionalProperties"], false);
    assert_eq!(
        member["required"],
        serde_json::json!([
            "id",
            "tenant_id",
            "user_id",
            "status",
            "created_at",
            "updated_at"
        ])
    );
    let create_member = &schemas["CreateMemberRequest"];
    assert_eq!(object_keys(&create_member["properties"]), vec!["user_id"]);
    assert_eq!(create_member["required"], serde_json::json!(["user_id"]));
    assert_eq!(create_member["additionalProperties"], false);
    assert!(create_member["properties"].get("tenant_id").is_none());
    assert!(create_member["properties"].get("status").is_none());
    let update_member = &schemas["UpdateMemberRequest"];
    assert_eq!(object_keys(&update_member["properties"]), vec!["status"]);
    assert_eq!(update_member["additionalProperties"], false);
    assert!(update_member["properties"].get("tenant_id").is_none());
    assert!(update_member["properties"].get("user_id").is_none());
    assert_eq!(
        update_member["properties"]["status"]["$ref"],
        "#/components/schemas/MemberStatus"
    );
    assert_eq!(
        schemas["MemberSuccess"]["properties"]["data"]["$ref"],
        "#/components/schemas/Member"
    );
    assert_eq!(
        schemas["MemberListSuccess"]["properties"]["data"]["items"]["$ref"],
        "#/components/schemas/Member"
    );

    for path in [
        "/api/v1/tenants/{tenant_id}",
        "/api/v1/tenant/members",
        "/api/v1/tenant/members/{member_id}",
    ] {
        assert!(
            doc["paths"][path].get("delete").is_none(),
            "unexpected delete: {path}"
        );
    }
    let restore = &doc["paths"]["/api/v1/tenant/members/{member_id}/restore"]["post"];
    assert!(restore.get("requestBody").is_none());
    assert!(restore["responses"].get("200").is_some());
    assert!(restore["responses"].get("409").is_some());
    let create_tenant = &doc["paths"]["/api/v1/tenants"]["post"];
    assert!(create_tenant["responses"].get("200").is_some());
    assert!(create_tenant["responses"]["200"].get("headers").is_some());
    for path in [
        "/api/v1/tenants/{tenant_id}/members",
        "/api/v1/tenants/{tenant_id}/members/{member_id}",
        "/api/v1/tenants/{tenant_id}/members/{member_id}/restore",
    ] {
        assert!(
            doc["paths"].get(path).is_none(),
            "platform member route must not exist: {path}"
        );
    }
    for path in [
        "/api/v1/tenant/members",
        "/api/v1/tenant/members/{member_id}",
        "/api/v1/tenant/members/{member_id}/restore",
    ] {
        let item = doc["paths"][path].as_object().unwrap();
        for operation in item.values() {
            assert_eq!(operation["x-route-policy"], "Tenant");
            assert!(
                !references(operation, "TenantSelectionHeader"),
                "{path} must not accept a client tenant scope header"
            );
        }
    }
    assert!(
        doc["components"]["parameters"]
            .get("TenantSelectionHeader")
            .is_none()
    );
}

#[test]
fn openapi_authorization_catalog_and_role_contracts_are_whitelisted() {
    let doc = openapi();
    let schemas = &doc["components"]["schemas"];

    assert_eq!(
        schemas["ResourceScope"]["enum"],
        serde_json::json!(["platform", "tenant"])
    );
    for status in ["ResourceStatus", "PermissionStatus", "RoleStatus"] {
        assert_eq!(
            schemas[status]["enum"],
            serde_json::json!(["active", "disabled"]),
            "{status}"
        );
    }

    let resource = &schemas["Resource"];
    assert_eq!(
        object_keys(&resource["properties"]),
        vec![
            "code",
            "created_at",
            "description",
            "id",
            "name",
            "scope",
            "status",
            "updated_at",
        ]
    );
    assert_eq!(resource["additionalProperties"], false);
    assert_eq!(
        resource["required"],
        serde_json::json!([
            "id",
            "code",
            "name",
            "scope",
            "status",
            "description",
            "created_at",
            "updated_at"
        ])
    );

    let permission = &schemas["Permission"];
    assert_eq!(
        object_keys(&permission["properties"]),
        vec![
            "action",
            "code",
            "created_at",
            "description",
            "id",
            "resource_code",
            "resource_id",
            "scope",
            "status",
            "updated_at",
        ]
    );
    assert_eq!(permission["additionalProperties"], false);
    assert_eq!(
        permission["properties"]["scope"]["$ref"],
        "#/components/schemas/ResourceScope"
    );

    let role = &schemas["Role"];
    assert_eq!(
        object_keys(&role["properties"]),
        vec![
            "code",
            "created_at",
            "description",
            "id",
            "is_system",
            "name",
            "status",
            "tenant_id",
            "updated_at",
            "version",
        ]
    );
    assert_eq!(role["additionalProperties"], false);
    assert_eq!(role["properties"]["version"]["minimum"], 1);
    assert_eq!(
        role["properties"]["tenant_id"]["anyOf"],
        serde_json::json!([
            { "$ref": "#/components/schemas/SnowflakeId" },
            { "type": "null" }
        ])
    );

    let create_role = &schemas["CreateRoleRequest"];
    assert_eq!(
        object_keys(&create_role["properties"]),
        vec!["code", "description", "name"]
    );
    assert_eq!(create_role["required"], serde_json::json!(["code", "name"]));
    assert_eq!(create_role["additionalProperties"], false);
    for protected in [
        "tenant_id",
        "id",
        "is_system",
        "status",
        "version",
        "created_at",
    ] {
        assert!(
            create_role["properties"].get(protected).is_none(),
            "CreateRoleRequest must not expose {protected}"
        );
    }

    let update_role = &schemas["UpdateRoleRequest"];
    assert_eq!(
        object_keys(&update_role["properties"]),
        vec!["description", "name", "status", "version"]
    );
    assert_eq!(update_role["required"], serde_json::json!(["version"]));
    assert_eq!(update_role["properties"]["version"]["minimum"], 1);
    assert_eq!(update_role["properties"]["name"]["minLength"], 1);
    assert!(
        update_role["properties"]["description"]["type"]
            .as_array()
            .unwrap()
            .contains(&serde_json::json!("null"))
    );
    assert_eq!(update_role["additionalProperties"], false);
    for protected in ["tenant_id", "code", "is_system", "id", "created_at"] {
        assert!(
            update_role["properties"].get(protected).is_none(),
            "UpdateRoleRequest must not expose {protected}"
        );
    }

    let grant = &schemas["GrantPermissionRequest"];
    assert_eq!(object_keys(&grant["properties"]), vec!["permission_codes"]);
    assert_eq!(grant["required"], serde_json::json!(["permission_codes"]));
    assert_eq!(grant["properties"]["permission_codes"]["type"], "array");
    assert_eq!(grant["properties"]["permission_codes"]["minItems"], 1);
    assert_eq!(
        grant["properties"]["permission_codes"]["items"]["pattern"],
        "^[a-z0-9_-]+:[a-z0-9_-]+:[a-z0-9_-]+$"
    );
    assert_eq!(grant["additionalProperties"], false);

    for (schema, item) in [
        ("ResourceSuccess", "Resource"),
        ("PermissionSuccess", "Permission"),
        ("RoleSuccess", "Role"),
    ] {
        assert_eq!(
            schemas[schema]["properties"]["data"]["$ref"],
            format!("#/components/schemas/{item}")
        );
        assert_eq!(schemas[schema]["additionalProperties"], false);
    }
    for (schema, item) in [
        ("ResourceListSuccess", "Resource"),
        ("PermissionListSuccess", "Permission"),
        ("RoleListSuccess", "Role"),
    ] {
        assert_eq!(schemas[schema]["properties"]["data"]["type"], "array");
        assert_eq!(
            schemas[schema]["properties"]["data"]["items"]["$ref"],
            format!("#/components/schemas/{item}")
        );
        assert_eq!(
            schemas[schema]["properties"]["pagination"]["$ref"],
            "#/components/schemas/Pagination"
        );
        assert_eq!(schemas[schema]["additionalProperties"], false);
    }
    for (schema, item) in [
        ("PermissionArraySuccess", "Permission"),
        ("RoleArraySuccess", "Role"),
    ] {
        assert_eq!(schemas[schema]["properties"]["data"]["type"], "array");
        assert_eq!(
            schemas[schema]["properties"]["data"]["items"]["$ref"],
            format!("#/components/schemas/{item}")
        );
        assert!(schemas[schema]["properties"].get("pagination").is_none());
        assert_eq!(schemas[schema]["additionalProperties"], false);
    }
}

#[test]
fn openapi_authorization_operations_encode_version_scope_and_responses() {
    let doc = openapi();
    let parameters = &doc["components"]["parameters"];
    for name in [
        "RoleId",
        "PermissionId",
        "VersionQuery",
        "RoleSort",
        "RoleStatusFilter",
        "RoleIsSystemFilter",
        "RoleSearch",
        "PermissionSort",
        "PermissionResourceCodeFilter",
        "PermissionScopeFilter",
        "PermissionStatusFilter",
        "PermissionSearch",
        "ResourceSort",
        "ResourceScopeFilter",
        "ResourceStatusFilter",
        "ResourceSearch",
    ] {
        assert!(
            parameters.get(name).is_some(),
            "missing component parameter {name}"
        );
    }
    assert_eq!(parameters["VersionQuery"]["required"], true);
    assert_eq!(parameters["VersionQuery"]["schema"]["minimum"], 1);

    let tenant_paths = [
        "/api/v1/tenant/permissions",
        "/api/v1/tenant/roles",
        "/api/v1/tenant/roles/{role_id}",
        "/api/v1/tenant/roles/{role_id}/permissions",
        "/api/v1/tenant/roles/{role_id}/permissions/{permission_id}",
        "/api/v1/tenant/members/{member_id}/roles",
        "/api/v1/tenant/members/{member_id}/roles/{role_id}",
    ];
    for path in tenant_paths {
        for (method, operation) in doc["paths"][path].as_object().unwrap() {
            assert_eq!(operation["x-route-policy"], "Tenant", "{method} {path}");
            assert!(
                !references(operation, "TenantSelectionHeader"),
                "{method} {path} must not accept a client tenant scope header"
            );
        }
    }

    let platform_cross_tenant_paths = [
        "/api/v1/platform/tenants/{tenant_id}/roles",
        "/api/v1/platform/tenants/{tenant_id}/members/{member_id}/roles",
        "/api/v1/platform/tenants/{tenant_id}/members/{member_id}/roles/{role_id}",
    ];
    for path in platform_cross_tenant_paths {
        assert!(
            doc["paths"].get(path).is_none(),
            "platform cross-tenant route must not exist: {path}"
        );
    }

    for path in ["/api/v1/tenant/roles", "/api/v1/platform/roles"] {
        let create = &doc["paths"][path]["post"];
        assert!(create["responses"].get("200").is_some());
        assert!(
            create["responses"]["200"]["headers"]
                .get("Location")
                .is_some()
        );
    }
    for path in [
        "/api/v1/tenant/roles/{role_id}",
        "/api/v1/platform/roles/{role_id}",
    ] {
        let item = &doc["paths"][path];
        assert_eq!(
            item["patch"]["responses"]["412"]["$ref"], "#/components/responses/PreconditionFailed",
            "PATCH {path} must map version conflicts to 412"
        );
        assert!(
            references(&item["delete"], "VersionQuery"),
            "role DELETE {path} must require version"
        );
    }
    for path in [
        "/api/v1/tenant/roles/{role_id}",
        "/api/v1/tenant/roles/{role_id}/permissions/{permission_id}",
        "/api/v1/tenant/members/{member_id}/roles/{role_id}",
        "/api/v1/platform/roles/{role_id}",
        "/api/v1/platform/roles/{role_id}/permissions/{permission_id}",
        "/api/v1/platform/users/{user_id}/roles/{role_id}",
    ] {
        let item = doc["paths"][path].as_object().unwrap();
        for operation in item.values() {
            if operation.get("requestBody").is_none() && operation["responses"].get("200").is_some()
            {
                assert!(
                    operation["responses"]["200"].get("content").is_some(),
                    "success response must contain an envelope"
                );
            }
        }
    }
    for path in [
        "/api/v1/tenant/roles/{role_id}/permissions",
        "/api/v1/platform/roles/{role_id}/permissions",
    ] {
        let grant = &doc["paths"][path]["post"];
        assert!(grant["responses"].get("200").is_some());
        assert!(
            grant["responses"]["200"]
                .get("headers")
                .and_then(|headers| headers.get("Location"))
                .is_none()
        );
        assert_eq!(
            grant["responses"]["200"]["content"]["application/json"]["schema"]["$ref"],
            "#/components/schemas/PermissionArraySuccess"
        );
    }
    assert!(
        doc["paths"]["/api/v1/tenant/roles/{role_id}/permissions/{permission_id}"]
            ["delete"]["responses"]["200"]
            .get("content")
            .is_some()
    );
}

#[test]
fn openapi_documents_tenant_isolation_flow_and_header_semantics() {
    let doc = openapi();
    let info = doc["info"]["description"].as_str().unwrap();
    let ordered = [
        "验证固定 HS256 Access Token",
        "提取令牌中的 user_id 与可选 tenant_id",
        "从数据库确认全局 User 为 active",
        "仅 Tenant 策略要求令牌携带租户作用域",
        "校验目标 Tenant 为 active 且存在唯一 active 成员",
        "构造可信 TenantContext",
        "主体限流",
        "授权钩子",
        "Handler 与带 tenant_id 的业务 SQL",
    ];
    let mut last = 0;
    for phrase in ordered {
        let index = info
            .find(phrase)
            .unwrap_or_else(|| panic!("info.description missing: {phrase}"));
        assert!(index >= last, "info.description out of order: {phrase}");
        last = index;
    }
    for phrase in [
        "租户作用域只来自 Access Token 声明",
        "统一登录仅接受 username 与密码并签发无租户作用域令牌",
        "登录响应返回 Workspace 模型",
        "active 平台角色产生 platform 工作区（PLATFORM）",
        "active 租户成员关系产生按租户 ID 升序的 tenant:<id> 工作区（TENANT）",
        "/api/v1/auth/switch-tenant",
        "Platform 策略不依赖令牌的租户作用域",
        "缺少租户作用域且路由为 Tenant 策略时 401 AUTH.AUTHENTICATION_REQUIRED",
        "任一前置门禁失败均不构造 TenantContext",
        "授权通过前不执行 Handler 或租户业务 SQL",
        "casbin-rs",
        "缺少显式 allow、未注册/停用权限或跨域权限均拒绝",
        "平台资格与平台权限不自动产生租户域授权",
        "X-Tenant-ID 已被移除并被忽略",
    ] {
        assert!(info.contains(phrase), "info.description missing: {phrase}");
    }

    let switch = doc["components"]["schemas"]["SwitchTenantRequest"]["properties"]["tenant_id"]
        ["description"]
        .as_str()
        .unwrap();
    for phrase in [
        "目标租户 ID",
        "active 租户",
        "唯一 active 成员关系",
        "403 TENANT.ACCESS_DENIED",
    ] {
        assert!(
            switch.contains(phrase),
            "SwitchTenantRequest tenant_id missing: {phrase}"
        );
    }

    let bearer = doc["components"]["securitySchemes"]["BearerAuth"]["description"]
        .as_str()
        .unwrap();
    for phrase in [
        "验签成功只得到候选用户 ID 与可选租户作用域",
        "全局 User 存在且为 active",
        "Tenant 策略要求令牌携带租户作用域",
        "401 AUTH.AUTHENTICATION_REQUIRED",
        "Platform 策略不依赖令牌的租户作用域",
        "不构造 TenantContext",
        "授权通过前不执行 Handler 或业务 SQL",
        "由 casbin-rs 对 active 角色与 active 权限的显式并集求值",
        "缺少显式 allow、未注册/停用或跨域权限一律拒绝",
        "平台角色不产生租户域成员关系或授权",
        "Refresh Token、Cookie 或 query Token 不被接受",
    ] {
        assert!(
            bearer.contains(phrase),
            "BearerAuth description missing: {phrase}"
        );
    }

    let forbidden = doc["components"]["responses"]["Forbidden"]["description"]
        .as_str()
        .unwrap();
    for phrase in [
        "全局 User 不存在/disabled",
        "TENANT.ACCESS_DENIED",
        "AUTH.PERMISSION_DENIED",
        "不泄露",
        "授权通过前不执行 Handler 或业务 SQL",
    ] {
        assert!(
            forbidden.contains(phrase),
            "Forbidden response missing: {phrase}"
        );
    }
    let bad_request = doc["components"]["responses"]["BadRequest"]["description"]
        .as_str()
        .unwrap();
    for phrase in [
        "请求 JSON、路径或字段不符合可写 schema/格式",
        "登录请求出现 tenant_id 等未知字段或切换租户请求的 tenant_id 格式非法均返回 400 COMMON.BAD_REQUEST",
    ] {
        assert!(
            bad_request.contains(phrase),
            "BadRequest response missing: {phrase}"
        );
    }
    let unauthorized = doc["components"]["responses"]["Unauthorized"]["description"]
        .as_str()
        .unwrap();
    assert!(unauthorized.contains("在 User 状态校验、租户解析、主体限流、授权与 Handler 前拒绝"));

    let not_found = doc["components"]["responses"]["NotFound"]["description"]
        .as_str()
        .unwrap();
    for code in [
        "ROLE.NOT_FOUND",
        "PERMISSION.NOT_FOUND",
        "RESOURCE.NOT_FOUND",
        "跨租户",
    ] {
        assert!(
            not_found.contains(code),
            "NotFound response missing: {code}"
        );
    }
    let conflict = doc["components"]["responses"]["Conflict"]["description"]
        .as_str()
        .unwrap();
    for code in [
        "ROLE.CODE_CONFLICT",
        "ROLE.SYSTEM_PROTECTED",
        "ROLE.IN_USE",
        "CATALOG.SCOPE_CONFLICT",
    ] {
        assert!(conflict.contains(code), "Conflict response missing: {code}");
    }
    let precondition = doc["components"]["responses"]["PreconditionFailed"]["description"]
        .as_str()
        .unwrap();
    assert!(precondition.contains("ROLE.VERSION_CONFLICT"));
    assert!(precondition.contains("version 保持不变"));
    let validation = doc["components"]["responses"]["ValidationFailed"]["description"]
        .as_str()
        .unwrap();
    for code in [
        "ROLE.VALIDATION_FAILED",
        "ROLE.ASSIGNMENT_TARGET_INVALID",
        "PERMISSION.NOT_ASSIGNABLE",
        "CATALOG.VALIDATION_FAILED",
    ] {
        assert!(
            validation.contains(code),
            "ValidationFailed response missing: {code}"
        );
    }

    for (path, item) in doc["paths"].as_object().unwrap() {
        for (method, operation) in item.as_object().unwrap() {
            if operation["x-route-policy"] == "Tenant" {
                continue;
            }
            let declares_tenant_header = operation
                .get("parameters")
                .and_then(Value::as_array)
                .is_some_and(|parameters| {
                    parameters.iter().any(|parameter| {
                        parameter.get("$ref")
                            == Some(&serde_json::json!(
                                "#/components/parameters/TenantSelectionHeader"
                            ))
                    })
                });
            assert!(
                !declares_tenant_header,
                "{method} {path} must not declare the Tenant selection header"
            );
        }
    }
}
