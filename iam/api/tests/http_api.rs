mod common;

use axum::http::{Method, StatusCode, header};
use common::{
    CREDENTIAL_SEGMENT, PLATFORM_TOKEN, TENANT_TOKEN, TestResponse, error_code, platform_harness,
    request, state, tenant_harness,
};
use iam_database::PgPool;
use serde_json::{Value, json};

fn credential_path(user_id: &str) -> String {
    format!("/api/v1/users/{user_id}/{CREDENTIAL_SEGMENT}")
}

fn assert_error(response: &TestResponse, status: StatusCode, code: &str) -> Value {
    assert_eq!(response.status, status);
    assert_eq!(
        response.headers.get(header::CONTENT_TYPE).unwrap(),
        "application/json"
    );
    let body = response.json();
    assert_eq!(body["code"], code);
    let request_id = body["request_id"].as_str().unwrap();
    assert_eq!(
        request_id
            .parse::<iam_http::RequestId>()
            .unwrap()
            .as_uuid()
            .get_version_num(),
        7
    );
    assert_eq!(
        response
            .headers
            .get("x-request-id")
            .unwrap()
            .to_str()
            .unwrap(),
        request_id
    );
    body
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn user_http_contract_preserves_state_on_errors_and_forbids_delete(pool: PgPool) {
    let ids = common::ids();
    let harness = platform_harness(
        pool,
        ids,
        &[
            "platform:user:read",
            "platform:user:create",
            "platform:user:update",
            "platform:credential:read",
            "platform:credential:write",
        ],
    );
    let create = request(
        &harness.router,
        Method::POST,
        "/api/v1/users",
        Some(PLATFORM_TOKEN),
        Some(json!({
            "username": "  Alice.Admin  ",
            "email": " Alice@Example.COM ",
            "display_name": "  Alice  "
        })),
        &[],
    )
    .await;
    assert_eq!(create.status, StatusCode::OK);
    let created = create.json();
    let alice_id = created["data"]["id"].as_str().unwrap().to_owned();
    assert_eq!(
        create.headers.get(header::LOCATION).unwrap(),
        format!("/api/v1/users/{alice_id}").as_str()
    );
    assert_eq!(created["data"]["username"], "alice.admin");
    assert_eq!(created["data"]["email"], "alice@example.com");
    assert_eq!(created["data"]["display_name"], "Alice");
    assert_eq!(created["data"]["status"], "active");
    assert_eq!(created["data"].as_object().unwrap().len(), 7);
    assert_eq!(
        create
            .headers
            .get("x-request-id")
            .unwrap()
            .to_str()
            .unwrap(),
        created["request_id"].as_str().unwrap()
    );
    assert!(
        created["request_id"]
            .as_str()
            .unwrap()
            .parse::<iam_http::RequestId>()
            .is_ok()
    );
    assert!(created["data"].get("password").is_none());
    assert!(created["data"].get("credential_hash").is_none());

    let duplicate_username = request(
        &harness.router,
        Method::POST,
        "/api/v1/users",
        Some(PLATFORM_TOKEN),
        Some(json!({
            "username": " ALICE.ADMIN ",
            "email": "other@example.com"
        })),
        &[],
    )
    .await;
    assert_error(
        &duplicate_username,
        StatusCode::CONFLICT,
        "USER.USERNAME_CONFLICT",
    );
    let duplicate_email = request(
        &harness.router,
        Method::POST,
        "/api/v1/users",
        Some(PLATFORM_TOKEN),
        Some(json!({
            "username": "other.user",
            "email": " ALICE@EXAMPLE.COM "
        })),
        &[],
    )
    .await;
    assert_error(
        &duplicate_email,
        StatusCode::CONFLICT,
        "USER.EMAIL_CONFLICT",
    );
    let invalid = request(
        &harness.router,
        Method::POST,
        "/api/v1/users",
        Some(PLATFORM_TOKEN),
        Some(json!({"username":"bad name","email":"valid@example.com"})),
        &[],
    )
    .await;
    let invalid_body = assert_error(
        &invalid,
        StatusCode::UNPROCESSABLE_ENTITY,
        "USER.VALIDATION_FAILED",
    );
    assert!(invalid_body.get("errors").is_none());
    assert_eq!(error_code(&invalid), "USER.VALIDATION_FAILED");

    let bob = request(
        &harness.router,
        Method::POST,
        "/api/v1/users",
        Some(PLATFORM_TOKEN),
        Some(json!({"username":"bob","email":"bob@example.com"})),
        &[],
    )
    .await;
    assert_eq!(bob.status, StatusCode::OK);
    let bob_id = bob.json()["data"]["id"].as_str().unwrap().to_owned();

    let empty_disabled = request(
        &harness.router,
        Method::GET,
        "/api/v1/users?status=disabled",
        Some(PLATFORM_TOKEN),
        None,
        &[],
    )
    .await;
    assert_eq!(empty_disabled.status, StatusCode::OK);
    let empty_body = empty_disabled.json();
    assert_eq!(empty_body["data"], json!([]));
    assert_eq!(empty_body["pagination"]["total"], 0);
    assert_eq!(empty_body["pagination"]["total_pages"], 0);

    let listed = request(
        &harness.router,
        Method::GET,
        "/api/v1/users?status=active&sort=-created_at&page=1&page_size=1",
        Some(PLATFORM_TOKEN),
        None,
        &[],
    )
    .await;
    assert_eq!(listed.status, StatusCode::OK);
    let listed_body = listed.json();
    assert_eq!(listed_body["data"].as_array().unwrap().len(), 1);
    assert_eq!(listed_body["pagination"]["total"], 3);
    assert_eq!(listed_body["pagination"]["total_pages"], 3);
    assert_eq!(listed_body["pagination"]["has_next"], true);
    assert_eq!(
        listed
            .headers
            .get("x-request-id")
            .unwrap()
            .to_str()
            .unwrap(),
        listed_body["request_id"].as_str().unwrap()
    );
    let bad_page = request(
        &harness.router,
        Method::GET,
        "/api/v1/users?page=0",
        Some(PLATFORM_TOKEN),
        None,
        &[],
    )
    .await;
    let bad_page_body = assert_error(
        &bad_page,
        StatusCode::UNPROCESSABLE_ENTITY,
        "USER.VALIDATION_FAILED",
    );
    assert!(bad_page_body.get("errors").is_none());
    let bad_sort = request(
        &harness.router,
        Method::GET,
        "/api/v1/users?sort=username;DROP",
        Some(PLATFORM_TOKEN),
        None,
        &[],
    )
    .await;
    let bad_sort_body = assert_error(
        &bad_sort,
        StatusCode::UNPROCESSABLE_ENTITY,
        "USER.VALIDATION_FAILED",
    );
    assert!(bad_sort_body.get("errors").is_none());

    let detail = request(
        &harness.router,
        Method::GET,
        &format!("/api/v1/users/{alice_id}"),
        Some(PLATFORM_TOKEN),
        None,
        &[],
    )
    .await;
    assert_eq!(detail.status, StatusCode::OK);
    assert_eq!(detail.json()["data"]["id"], alice_id);
    let missing = request(
        &harness.router,
        Method::GET,
        "/api/v1/users/9007199254740993",
        Some(PLATFORM_TOKEN),
        None,
        &[],
    )
    .await;
    assert_error(&missing, StatusCode::NOT_FOUND, "USER.NOT_FOUND");

    let missing_display = request(
        &harness.router,
        Method::PATCH,
        &format!("/api/v1/users/{alice_id}"),
        Some(PLATFORM_TOKEN),
        Some(json!({})),
        &[],
    )
    .await;
    assert_eq!(missing_display.status, StatusCode::OK);
    assert_eq!(missing_display.json()["data"]["display_name"], "Alice");
    let cleared = request(
        &harness.router,
        Method::PATCH,
        &format!("/api/v1/users/{alice_id}"),
        Some(PLATFORM_TOKEN),
        Some(json!({"display_name": null})),
        &[],
    )
    .await;
    assert_eq!(cleared.status, StatusCode::OK);
    assert_eq!(cleared.json()["data"]["display_name"], Value::Null);
    let updated = request(
        &harness.router,
        Method::PATCH,
        &format!("/api/v1/users/{alice_id}"),
        Some(PLATFORM_TOKEN),
        Some(json!({"display_name": "Updated Alice"})),
        &[],
    )
    .await;
    assert_eq!(updated.status, StatusCode::OK);
    assert_eq!(updated.json()["data"]["display_name"], "Updated Alice");
    let immutable_field = request(
        &harness.router,
        Method::PATCH,
        &format!("/api/v1/users/{alice_id}"),
        Some(PLATFORM_TOKEN),
        Some(json!({"display_name":"Should Not Apply","username":"changed"})),
        &[],
    )
    .await;
    assert_error(
        &immutable_field,
        StatusCode::BAD_REQUEST,
        "COMMON.BAD_REQUEST",
    );
    let unchanged = request(
        &harness.router,
        Method::GET,
        &format!("/api/v1/users/{alice_id}"),
        Some(PLATFORM_TOKEN),
        None,
        &[],
    )
    .await;
    assert_eq!(unchanged.json()["data"]["display_name"], "Updated Alice");
    let null_email = request(
        &harness.router,
        Method::PATCH,
        &format!("/api/v1/users/{alice_id}"),
        Some(PLATFORM_TOKEN),
        Some(json!({"email": null})),
        &[],
    )
    .await;
    let null_email_body = assert_error(
        &null_email,
        StatusCode::UNPROCESSABLE_ENTITY,
        "USER.VALIDATION_FAILED",
    );
    assert!(null_email_body.get("errors").is_none());
    let invalid_status = request(
        &harness.router,
        Method::PATCH,
        &format!("/api/v1/users/{alice_id}"),
        Some(PLATFORM_TOKEN),
        Some(json!({"status": "paused"})),
        &[],
    )
    .await;
    let invalid_status_body = assert_error(
        &invalid_status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "USER.VALIDATION_FAILED",
    );
    assert!(invalid_status_body.get("errors").is_none());
    let disabled = request(
        &harness.router,
        Method::PATCH,
        &format!("/api/v1/users/{alice_id}"),
        Some(PLATFORM_TOKEN),
        Some(json!({"status":"disabled"})),
        &[],
    )
    .await;
    assert_eq!(disabled.status, StatusCode::OK);
    assert_eq!(disabled.json()["data"]["status"], "disabled");
    let filtered = request(
        &harness.router,
        Method::GET,
        "/api/v1/users?status=disabled",
        Some(PLATFORM_TOKEN),
        None,
        &[],
    )
    .await;
    assert_eq!(filtered.json()["pagination"]["total"], 1);
    assert_eq!(filtered.json()["data"][0]["id"], alice_id);
    let disabled_again = request(
        &harness.router,
        Method::PATCH,
        &format!("/api/v1/users/{alice_id}"),
        Some(PLATFORM_TOKEN),
        Some(json!({"status":"active"})),
        &[],
    )
    .await;
    assert_eq!(disabled_again.json()["data"]["status"], "active");

    let delete = request(
        &harness.router,
        Method::DELETE,
        &format!("/api/v1/users/{alice_id}"),
        Some(PLATFORM_TOKEN),
        None,
        &[],
    )
    .await;
    assert_eq!(delete.status, StatusCode::METHOD_NOT_ALLOWED);
    let survives = request(
        &harness.router,
        Method::GET,
        &format!("/api/v1/users/{alice_id}"),
        Some(PLATFORM_TOKEN),
        None,
        &[],
    )
    .await;
    assert_eq!(survives.status, StatusCode::OK);
    let _ = bob_id;
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn credential_http_contract_whitelists_metadata_and_handles_missing(pool: PgPool) {
    let ids = common::ids();
    let harness = platform_harness(
        pool.clone(),
        ids.clone(),
        &[
            "platform:user:read",
            "platform:user:create",
            "platform:user:update",
            "platform:credential:read",
            "platform:credential:write",
        ],
    );
    let user = request(
        &harness.router,
        Method::POST,
        "/api/v1/users",
        Some(PLATFORM_TOKEN),
        Some(json!({"username":"http.credential","email":"http.credential@example.com"})),
        &[],
    )
    .await;
    let user_id = user.json()["data"]["id"].as_str().unwrap().to_owned();
    let path = credential_path(&user_id);
    let missing = request(
        &harness.router,
        Method::GET,
        &path,
        Some(PLATFORM_TOKEN),
        None,
        &[],
    )
    .await;
    assert_error(&missing, StatusCode::NOT_FOUND, "CREDENTIAL.NOT_FOUND");

    let first_passphrase = "valid-http-passphrase-one";
    let created = request(
        &harness.router,
        Method::PUT,
        &path,
        Some(PLATFORM_TOKEN),
        Some(json!({ "password": first_passphrase })),
        &[],
    )
    .await;
    assert_eq!(created.status, StatusCode::OK);
    let created_body = created.json();
    let metadata = &created_body["data"];
    assert_eq!(metadata.as_object().unwrap().len(), 5);
    assert_eq!(metadata["credential_type"], "password");
    assert!(metadata.get("credential_hash").is_none());
    assert!(metadata.get("password").is_none());
    assert!(!created.text().contains(first_passphrase));
    assert!(!created.text().contains("$argon2id$"));
    let credential_id = metadata["id"].as_str().unwrap().to_owned();

    let fetched = request(
        &harness.router,
        Method::GET,
        &path,
        Some(PLATFORM_TOKEN),
        None,
        &[],
    )
    .await;
    assert_eq!(fetched.status, StatusCode::OK);
    assert_eq!(fetched.json()["data"]["id"], credential_id);
    assert_eq!(fetched.json()["data"].as_object().unwrap().len(), 5);

    let second_passphrase = "valid-http-passphrase-two";
    let rotated = request(
        &harness.router,
        Method::PUT,
        &path,
        Some(PLATFORM_TOKEN),
        Some(json!({ "password": second_passphrase })),
        &[],
    )
    .await;
    assert_eq!(rotated.status, StatusCode::OK);
    assert_eq!(rotated.json()["data"]["id"], credential_id);
    let rotated_updated = rotated.json()["data"]["updated_at"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(!rotated.text().contains(second_passphrase));
    assert!(!rotated.text().contains("$argon2id$"));

    let invalid_sentinel = "SHORT-9f2";
    let invalid = request(
        &harness.router,
        Method::PUT,
        &path,
        Some(PLATFORM_TOKEN),
        Some(json!({ "password": invalid_sentinel })),
        &[],
    )
    .await;
    let invalid_body = assert_error(
        &invalid,
        StatusCode::UNPROCESSABLE_ENTITY,
        "CREDENTIAL.VALIDATION_FAILED",
    );
    assert!(invalid_body.get("errors").is_none());
    assert!(!invalid.text().contains(invalid_sentinel));

    let extra_field = request(
        &harness.router,
        Method::PUT,
        &path,
        Some(PLATFORM_TOKEN),
        Some(json!({
            "password": "valid-http-passphrase-three",
            "extra": true
        })),
        &[],
    )
    .await;
    assert_error(&extra_field, StatusCode::BAD_REQUEST, "COMMON.BAD_REQUEST");
    let missing_field = request(
        &harness.router,
        Method::PUT,
        &path,
        Some(PLATFORM_TOKEN),
        Some(json!({})),
        &[],
    )
    .await;
    assert_error(
        &missing_field,
        StatusCode::BAD_REQUEST,
        "COMMON.BAD_REQUEST",
    );
    let after_rejections = request(
        &harness.router,
        Method::GET,
        &path,
        Some(PLATFORM_TOKEN),
        None,
        &[],
    )
    .await;
    assert_eq!(
        after_rejections.json()["data"]["updated_at"],
        rotated_updated
    );

    let missing_user = ids.next_id().unwrap();
    let missing_path = credential_path(&missing_user.to_string());
    let missing_put = request(
        &harness.router,
        Method::PUT,
        &missing_path,
        Some(PLATFORM_TOKEN),
        Some(json!({ "password": "valid-missing-user-passphrase" })),
        &[],
    )
    .await;
    assert_error(&missing_put, StatusCode::NOT_FOUND, "CREDENTIAL.NOT_FOUND");
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM user_credentials WHERE user_id=$1")
        .bind(missing_user.get())
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 0);

    let deleted = request(
        &harness.router,
        Method::DELETE,
        &path,
        Some(PLATFORM_TOKEN),
        None,
        &[],
    )
    .await;
    assert_eq!(deleted.status, StatusCode::OK);
    assert_eq!(deleted.json()["data"], Value::Null);
    let gone = request(
        &harness.router,
        Method::GET,
        &path,
        Some(PLATFORM_TOKEN),
        None,
        &[],
    )
    .await;
    assert_error(&gone, StatusCode::NOT_FOUND, "CREDENTIAL.NOT_FOUND");
    let deleted_again = request(
        &harness.router,
        Method::DELETE,
        &path,
        Some(PLATFORM_TOKEN),
        None,
        &[],
    )
    .await;
    assert_error(
        &deleted_again,
        StatusCode::NOT_FOUND,
        "CREDENTIAL.NOT_FOUND",
    );
    let missing_delete = request(
        &harness.router,
        Method::DELETE,
        &missing_path,
        Some(PLATFORM_TOKEN),
        None,
        &[],
    )
    .await;
    assert_error(
        &missing_delete,
        StatusCode::NOT_FOUND,
        "CREDENTIAL.NOT_FOUND",
    );
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn all_six_policy_declarations_map_to_exact_permissions(pool: PgPool) {
    let ids = common::ids();
    let harness = platform_harness(
        pool,
        ids,
        &[
            "platform:user:read",
            "platform:user:create",
            "platform:user:update",
            "platform:credential:read",
            "platform:credential:write",
        ],
    );
    let created = request(
        &harness.router,
        Method::POST,
        "/api/v1/users",
        Some(PLATFORM_TOKEN),
        Some(json!({"username":"permission.alice","email":"permission.alice@example.com"})),
        &[],
    )
    .await;
    let user_id = created.json()["data"]["id"].as_str().unwrap().to_owned();
    let path = credential_path(&user_id);
    let credential = request(
        &harness.router,
        Method::PUT,
        &path,
        Some(PLATFORM_TOKEN),
        Some(json!({ "password": "permission-passphrase-one" })),
        &[],
    )
    .await;
    assert_eq!(credential.status, StatusCode::OK);
    harness.authorized.lock().unwrap().clear();

    let responses = [
        request(
            &harness.router,
            Method::GET,
            "/api/v1/users",
            Some(PLATFORM_TOKEN),
            None,
            &[],
        )
        .await,
        request(
            &harness.router,
            Method::POST,
            "/api/v1/users",
            Some(PLATFORM_TOKEN),
            Some(json!({"username":"permission.bob","email":"permission.bob@example.com"})),
            &[],
        )
        .await,
        request(
            &harness.router,
            Method::GET,
            &format!("/api/v1/users/{user_id}"),
            Some(PLATFORM_TOKEN),
            None,
            &[],
        )
        .await,
        request(
            &harness.router,
            Method::PATCH,
            &format!("/api/v1/users/{user_id}"),
            Some(PLATFORM_TOKEN),
            Some(json!({"display_name":"Permission Alice"})),
            &[],
        )
        .await,
        request(
            &harness.router,
            Method::GET,
            &path,
            Some(PLATFORM_TOKEN),
            None,
            &[],
        )
        .await,
        request(
            &harness.router,
            Method::PUT,
            &path,
            Some(PLATFORM_TOKEN),
            Some(json!({ "password": "permission-passphrase-two" })),
            &[],
        )
        .await,
        request(
            &harness.router,
            Method::DELETE,
            &path,
            Some(PLATFORM_TOKEN),
            None,
            &[],
        )
        .await,
    ];
    for response in &responses {
        assert!(!matches!(
            response.status,
            StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN
        ));
    }
    assert_eq!(responses[0].status, StatusCode::OK);
    assert_eq!(responses[1].status, StatusCode::OK);
    assert_eq!(responses[2].status, StatusCode::OK);
    assert_eq!(responses[3].status, StatusCode::OK);
    assert_eq!(responses[4].status, StatusCode::OK);
    assert_eq!(responses[5].status, StatusCode::OK);
    assert_eq!(responses[6].status, StatusCode::OK);
    let authorized = harness.authorized.lock().unwrap().clone();
    assert_eq!(
        authorized,
        vec![
            "platform:user:read",
            "platform:user:create",
            "platform:user:read",
            "platform:user:update",
            "platform:credential:read",
            "platform:credential:write",
            "platform:credential:write",
        ]
    );
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn missing_permissions_forged_identity_and_production_deny_all_have_no_effect(pool: PgPool) {
    let ids = common::ids();
    let restricted = platform_harness(pool.clone(), ids.clone(), &["platform:user:read"]);
    let list = request(
        &restricted.router,
        Method::GET,
        "/api/v1/users",
        Some(PLATFORM_TOKEN),
        None,
        &[],
    )
    .await;
    assert_eq!(list.status, StatusCode::OK);
    let denied_create = request(
        &restricted.router,
        Method::POST,
        "/api/v1/users",
        Some(PLATFORM_TOKEN),
        Some(json!({"username":"denied.create","email":"denied.create@example.com"})),
        &[],
    )
    .await;
    assert_error(
        &denied_create,
        StatusCode::FORBIDDEN,
        "AUTH.PERMISSION_DENIED",
    );
    let denied_credential = request(
        &restricted.router,
        Method::PUT,
        &credential_path("9007199254740993"),
        Some(PLATFORM_TOKEN),
        Some(json!({ "password": "denied-credential-passphrase" })),
        &[],
    )
    .await;
    assert_error(
        &denied_credential,
        StatusCode::FORBIDDEN,
        "AUTH.PERMISSION_DENIED",
    );
    let count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM users WHERE username <> 'platform.admin'")
            .fetch_one(&restricted.state.services.pool)
            .await
            .unwrap();
    assert_eq!(count, 0);

    let tenant = tenant_harness(
        pool.clone(),
        ids.clone(),
        &[
            "platform:user:read",
            "platform:user:create",
            "platform:user:update",
            "platform:credential:read",
            "platform:credential:write",
        ],
    );
    let tenant_create = request(
        &tenant.router,
        Method::POST,
        "/api/v1/users",
        Some(TENANT_TOKEN),
        Some(json!({"username":"tenant.denied","email":"tenant.denied@example.com"})),
        &[],
    )
    .await;
    assert_error(
        &tenant_create,
        StatusCode::FORBIDDEN,
        "AUTH.PERMISSION_DENIED",
    );
    assert!(tenant.authorized.lock().unwrap().is_empty());
    let forged = request(
        &tenant.router,
        Method::POST,
        "/api/v1/users",
        None,
        Some(json!({"username":"forged.user","email":"forged.user@example.com"})),
        &[
            ("x-user-id", "9007199254740993"),
            ("x-tenant-id", "9007199254740994"),
            ("x-platform", "true"),
        ],
    )
    .await;
    assert_error(
        &forged,
        StatusCode::UNAUTHORIZED,
        "AUTH.AUTHENTICATION_REQUIRED",
    );
    let forged_bearer = request(
        &tenant.router,
        Method::POST,
        "/api/v1/users",
        Some("forged-token"),
        Some(json!({"username":"forged.bearer","email":"forged.bearer@example.com"})),
        &[("x-tenant-id", "9007199254740994")],
    )
    .await;
    assert_error(
        &forged_bearer,
        StatusCode::UNAUTHORIZED,
        "AUTH.AUTHENTICATION_REQUIRED",
    );
    let count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM users WHERE username <> 'platform.admin'")
            .fetch_one(&tenant.state.services.pool)
            .await
            .unwrap();
    assert_eq!(count, 0);

    let production_state = state(pool, ids);
    let production =
        iam_api::build_router(production_state.clone(), iam_http::HttpOptions::default()).unwrap();
    let production_create = request(
        &production,
        Method::POST,
        "/api/v1/users",
        Some("forged-platform-token"),
        Some(json!({"username":"production.user","email":"production.user@example.com"})),
        &[("x-user-id", "9007199254740993")],
    )
    .await;
    assert_error(
        &production_create,
        StatusCode::UNAUTHORIZED,
        "AUTH.AUTHENTICATION_REQUIRED",
    );
    let count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM users WHERE username <> 'platform.admin'")
            .fetch_one(&production_state.services.pool)
            .await
            .unwrap();
    assert_eq!(count, 0);
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn production_platform_routes_ignore_tenant_header_and_deny_without_side_effects(
    pool: PgPool,
) {
    use iam_api::{AuditActor, NewUser, UserChanges, UserStatus};
    use iam_http::HttpOptions;
    use iam_http::RequestId;
    use secrecy::SecretString;

    let ids = common::ids();
    let state = common::state(pool.clone(), ids.clone());
    let actor = || AuditActor {
        request_id: RequestId::now_v7(),
        actor_id: ids.next_id().unwrap(),
    };
    let user = state
        .services
        .user
        .create(
            NewUser {
                username: "production.platform".into(),
                email: "production.platform@example.com".into(),
                display_name: None,
            },
            actor(),
        )
        .await
        .unwrap();
    let password = "production-platform-password";
    state
        .services
        .credential_commands
        .set_password(user.id, SecretString::from(password.to_owned()), actor())
        .await
        .unwrap();
    let router = iam_api::build_router(state.clone(), HttpOptions::default()).unwrap();
    let login = request(
        &router,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({"username": user.username, "password": password})),
        &[],
    )
    .await;
    assert_eq!(login.status, StatusCode::OK);
    let access = login.json()["data"]["access_token"]
        .as_str()
        .unwrap()
        .to_owned();

    let users_before: i64 =
        sqlx::query_scalar("SELECT count(*) FROM users WHERE username <> 'platform.admin'")
            .fetch_one(&pool)
            .await
            .unwrap();
    let tenants_before: i64 = sqlx::query_scalar("SELECT count(*) FROM tenants")
        .fetch_one(&pool)
        .await
        .unwrap();
    let audit_before: i64 = sqlx::query_scalar("SELECT count(*) FROM audit_events")
        .fetch_one(&pool)
        .await
        .unwrap();

    let create_denied = request(
        &router,
        Method::POST,
        "/api/v1/users",
        Some(&access),
        Some(json!({
            "username": "denied.by.gate",
            "email": "denied.by.gate@example.com"
        })),
        &[("x-tenant-id", "not-an-id")],
    )
    .await;
    assert_error(
        &create_denied,
        StatusCode::FORBIDDEN,
        "AUTH.PERMISSION_DENIED",
    );
    let list_denied = request(
        &router,
        Method::GET,
        "/api/v1/users",
        Some(&access),
        None,
        &[("x-tenant-id", "not-an-id")],
    )
    .await;
    assert_error(
        &list_denied,
        StatusCode::FORBIDDEN,
        "AUTH.PERMISSION_DENIED",
    );
    let tenant_list_denied = request(
        &router,
        Method::GET,
        "/api/v1/tenants",
        Some(&access),
        None,
        &[("x-tenant-id", "not-an-id")],
    )
    .await;
    assert_error(
        &tenant_list_denied,
        StatusCode::FORBIDDEN,
        "AUTH.PERMISSION_DENIED",
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM users WHERE username <> 'platform.admin'"
        )
        .fetch_one(&pool)
        .await
        .unwrap(),
        users_before
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM tenants")
            .fetch_one(&pool)
            .await
            .unwrap(),
        tenants_before
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM audit_events")
            .fetch_one(&pool)
            .await
            .unwrap(),
        audit_before
    );

    state
        .services
        .user
        .update(
            user.id,
            UserChanges {
                status: Some(UserStatus::Disabled),
                ..Default::default()
            },
            actor(),
        )
        .await
        .unwrap();
    let users_after_disable: i64 =
        sqlx::query_scalar("SELECT count(*) FROM users WHERE username <> 'platform.admin'")
            .fetch_one(&pool)
            .await
            .unwrap();
    let audit_after_disable: i64 = sqlx::query_scalar("SELECT count(*) FROM audit_events")
        .fetch_one(&pool)
        .await
        .unwrap();
    let disabled_denied = request(
        &router,
        Method::POST,
        "/api/v1/users",
        Some(&access),
        Some(json!({
            "username": "disabled.by.gate",
            "email": "disabled.by.gate@example.com"
        })),
        &[("x-tenant-id", "not-an-id")],
    )
    .await;
    assert_error(
        &disabled_denied,
        StatusCode::FORBIDDEN,
        "AUTH.PERMISSION_DENIED",
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM users WHERE username <> 'platform.admin'"
        )
        .fetch_one(&pool)
        .await
        .unwrap(),
        users_after_disable
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM audit_events")
            .fetch_one(&pool)
            .await
            .unwrap(),
        audit_after_disable
    );
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn production_tenant_routes_deny_platform_only_and_unprivileged_users(pool: PgPool) {
    use iam_api::{AuditActor, NewMember, NewRole, NewTenant, NewUser};
    use iam_http::HttpOptions;
    use iam_http::RequestId;
    use secrecy::SecretString;

    let ids = common::ids();
    let state = common::state(pool.clone(), ids.clone());
    state.services.catalog.sync().await.unwrap();
    let actor = || AuditActor {
        request_id: RequestId::now_v7(),
        actor_id: ids.next_id().unwrap(),
    };
    let tenant = state
        .services
        .tenant
        .create(
            NewTenant {
                code: "production.tenant.denied".into(),
                name: "Production Tenant Denied".into(),
            },
            actor(),
        )
        .await
        .unwrap();
    let user = state
        .services
        .user
        .create(
            NewUser {
                username: "production.tenant.denied".into(),
                email: "production.tenant.denied@example.com".into(),
                display_name: None,
            },
            actor(),
        )
        .await
        .unwrap();
    let password = "production-platform-password";
    state
        .services
        .credential_commands
        .set_password(user.id, SecretString::from(password.to_owned()), actor())
        .await
        .unwrap();
    let router = iam_api::build_router(state.clone(), HttpOptions::default()).unwrap();
    let login = request(
        &router,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({"username": user.username, "password": password})),
        &[],
    )
    .await;
    assert_eq!(login.status, StatusCode::OK);
    let access = login.json()["data"]["access_token"]
        .as_str()
        .unwrap()
        .to_owned();
    let tenant_id = tenant.id.get().to_string();
    let headers = [("x-tenant-id", "not-an-id")];

    let no_scope = request(
        &router,
        Method::GET,
        "/api/v1/tenant/members",
        Some(&access),
        None,
        &headers,
    )
    .await;
    assert_error(
        &no_scope,
        StatusCode::UNAUTHORIZED,
        "AUTH.AUTHENTICATION_REQUIRED",
    );

    let legacy_tenant_login = request(
        &router,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({
            "username": user.username,
            "password": password,
            "tenant_id": tenant_id
        })),
        &[],
    )
    .await;
    assert_error(
        &legacy_tenant_login,
        StatusCode::BAD_REQUEST,
        "COMMON.BAD_REQUEST",
    );

    let switch_denied = request(
        &router,
        Method::POST,
        "/api/v1/auth/switch-tenant",
        Some(&access),
        Some(json!({"tenant_id": tenant_id})),
        &[],
    )
    .await;
    assert_error(
        &switch_denied,
        StatusCode::FORBIDDEN,
        "TENANT.ACCESS_DENIED",
    );

    state
        .services
        .member_commands
        .add_trusted(tenant.id, NewMember { user_id: user.id }, actor())
        .await
        .unwrap();
    let scoped_login = request(
        &router,
        Method::POST,
        "/api/v1/auth/switch-tenant",
        Some(&access),
        Some(json!({"tenant_id": tenant_id})),
        &[],
    )
    .await;
    assert_eq!(scoped_login.status, StatusCode::OK);
    let scoped_access = scoped_login.json()["data"]["access_token"]
        .as_str()
        .unwrap()
        .to_owned();
    let no_permission = request(
        &router,
        Method::GET,
        "/api/v1/tenant/members",
        Some(&scoped_access),
        None,
        &headers,
    )
    .await;
    assert_error(
        &no_permission,
        StatusCode::FORBIDDEN,
        "AUTH.PERMISSION_DENIED",
    );

    let platform_role = state
        .services
        .role
        .create_platform(
            NewRole {
                code: "http_platform_only".into(),
                name: "HTTP Platform Only".into(),
                description: None,
            },
            actor(),
        )
        .await
        .unwrap();
    state
        .services
        .role
        .grant_permission_for_platform(platform_role.id, "platform:user:read", actor())
        .await
        .unwrap();
    state
        .services
        .role
        .assign_platform_user_role(user.id, platform_role.id, actor())
        .await
        .unwrap();
    let platform_domain_does_not_leak = request(
        &router,
        Method::GET,
        "/api/v1/tenant/members",
        Some(&scoped_access),
        None,
        &headers,
    )
    .await;
    assert_error(
        &platform_domain_does_not_leak,
        StatusCode::FORBIDDEN,
        "AUTH.PERMISSION_DENIED",
    );
}
