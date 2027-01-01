mod common;

use axum::{
    Router,
    http::{Method, StatusCode, header},
};
use chrono::Utc;
use common::{PLATFORM_TOKEN, TestResponse, platform_harness_with_options, request};
use iam_api::{AppState, AuditActor, NewUser, Services, User, UserChanges, UserStatus};
use iam_database::PgPool;
use iam_http::HttpOptions;
use iam_http::{RequestId, SnowflakeGenerator};
use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, Validation, decode, encode};
use secrecy::SecretString;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    io,
    sync::{Arc, Mutex, OnceLock},
};
use tracing_subscriber::fmt::MakeWriter;

const LOGIN_SECRET: &str = "auth-login-secret-678901";
const WRONG_SECRET: &str = "auth-wrong-secret-098765";
const JWT_SENTINEL: &str = "sentinel-jwt-secret-0123456789abcdef0123456789abcdef";
const LOGIN_SENTINEL: &str = "sentinel-login-secret-1234567890";
const WRONG_SENTINEL: &str = "sentinel-wrong-secret-0987654321";
const WRONG_JWT_SECRET: &str = "wrong-jwt-secret-0123456789abcdef0123456789abcdef";

fn actor(ids: &SnowflakeGenerator) -> AuditActor {
    AuditActor {
        request_id: RequestId::now_v7(),
        actor_id: ids.next_id().unwrap(),
    }
}

async fn create_user(
    state: &AppState,
    ids: &SnowflakeGenerator,
    username: &str,
    credential: Option<&str>,
) -> User {
    let user = state
        .services
        .user
        .create(
            NewUser {
                username: username.to_owned(),
                email: format!("{username}@example.com"),
                display_name: None,
            },
            actor(ids),
        )
        .await
        .unwrap();
    if let Some(credential) = credential {
        state
            .services
            .credential_commands
            .set_password(
                user.id,
                SecretString::from(credential.to_owned()),
                actor(ids),
            )
            .await
            .unwrap();
    }
    user
}

async fn disable_user(state: &AppState, ids: &SnowflakeGenerator, user: &User) {
    state
        .services
        .user
        .update(
            user.id,
            UserChanges {
                status: Some(UserStatus::Disabled),
                ..Default::default()
            },
            actor(ids),
        )
        .await
        .unwrap();
}

async fn login_request(
    router: &Router,
    username: &str,
    credential: &str,
    headers: &[(&str, &str)],
) -> TestResponse {
    request(
        router,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({
            "username": username,
            "password": credential,
        })),
        headers,
    )
    .await
}

async fn switch_tenant_request(
    router: &Router,
    access_token: &str,
    tenant_id: &str,
) -> TestResponse {
    request(
        router,
        Method::POST,
        "/api/v1/auth/switch-tenant",
        Some(access_token),
        Some(json!({"tenant_id": tenant_id})),
        &[],
    )
    .await
}

async fn refresh_request(
    router: &Router,
    refresh_token: &str,
    headers: &[(&str, &str)],
) -> TestResponse {
    request(
        router,
        Method::POST,
        "/api/v1/auth/refresh",
        None,
        Some(json!({"refresh_token": refresh_token})),
        headers,
    )
    .await
}

async fn login_tokens(router: &Router, username: &str, credential: &str) -> (String, String) {
    let response = login_request(router, username, credential, &[]).await;
    assert_eq!(response.status, StatusCode::OK);
    let body = response.json();
    (
        body["data"]["access_token"].as_str().unwrap().to_owned(),
        body["data"]["refresh_token"].as_str().unwrap().to_owned(),
    )
}

#[derive(Debug, Deserialize)]
struct JwtClaims {
    iss: String,
    aud: String,
    sub: String,
    #[serde(default)]
    tenant_id: Option<String>,
    jti: String,
    iat: u64,
    exp: u64,
    token_type: String,
}

#[derive(Serialize)]
struct EncodedClaims<'a> {
    iss: &'a str,
    aud: &'a str,
    sub: &'a str,
    jti: &'a str,
    iat: u64,
    exp: u64,
    token_type: &'a str,
}

fn decode_token(token: &str, audience: &str, secret: &str) -> JwtClaims {
    let mut validation = Validation::new(Algorithm::HS256);
    validation.leeway = 0;
    validation.validate_exp = true;
    validation.validate_aud = true;
    validation.set_issuer(&["iam-api"]);
    validation.set_audience(&[audience]);
    validation.set_required_spec_claims(&["exp", "iss", "aud", "sub"]);
    decode::<JwtClaims>(
        token,
        &DecodingKey::from_secret(secret.as_bytes()),
        &validation,
    )
    .unwrap()
    .claims
}

fn make_token(
    secret: &str,
    user_id: &str,
    audience: &str,
    token_type: &str,
    iat: u64,
    exp: u64,
) -> String {
    encode(
        &Header::new(Algorithm::HS256),
        &EncodedClaims {
            iss: "iam-api",
            aud: audience,
            sub: user_id,
            jti: "test-jti",
            iat,
            exp,
            token_type,
        },
        &EncodingKey::from_secret(secret.as_bytes()),
    )
    .unwrap()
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

fn assert_success_envelope(response: &TestResponse, body: &Value, supplied_id: &str) {
    assert_eq!(
        response.headers.get(header::CONTENT_TYPE).unwrap(),
        "application/json"
    );
    assert_eq!(
        response.headers.get(header::CACHE_CONTROL).unwrap(),
        "no-store"
    );
    assert_eq!(
        object_keys(body),
        vec!["code", "data", "message", "request_id"]
    );
    let request_id = body["request_id"].as_str().unwrap();
    assert_ne!(request_id, supplied_id);
    assert_eq!(
        request_id
            .parse::<RequestId>()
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
}

fn assert_error(response: &TestResponse, status: StatusCode, code: &str) -> Value {
    assert_eq!(response.status, status);
    assert_eq!(
        response.headers.get(header::CONTENT_TYPE).unwrap(),
        "application/json"
    );
    assert_eq!(
        response.headers.get(header::CACHE_CONTROL).unwrap(),
        "no-store"
    );
    let body = response.json();
    assert_eq!(body.as_object().unwrap().len(), 4);
    assert_eq!(body["data"], Value::Null);
    assert_eq!(body["code"], code);
    let request_id = body["request_id"].as_str().unwrap();
    assert_eq!(
        request_id
            .parse::<RequestId>()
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
    if status == StatusCode::UNAUTHORIZED {
        assert_eq!(
            response.headers.get(header::WWW_AUTHENTICATE).unwrap(),
            "Bearer"
        );
    }
    body
}

fn assert_response_omits(response: &TestResponse, needles: &[&str]) {
    let body = response.text();
    for needle in needles {
        assert!(!body.contains(needle), "response echoed forbidden value");
    }
    for value in response.headers.values() {
        let value = value.to_str().unwrap_or_default();
        for needle in needles {
            assert!(
                !value.contains(needle),
                "response header leaked forbidden value"
            );
        }
    }
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn public_auth_http_contract_and_refresh_flow(pool: PgPool) {
    let ids = common::ids();
    let state = common::state(pool, ids.clone());
    let user = create_user(&state, &ids, "contract.user", Some(LOGIN_SECRET)).await;
    let router = iam_api::build_router(state.clone(), HttpOptions::default()).unwrap();
    let supplied_id = "00000000-0000-7000-8000-000000000001";

    let login = login_request(
        &router,
        "  CONTRACT.USER ",
        LOGIN_SECRET,
        &[("x-request-id", supplied_id)],
    )
    .await;
    assert_eq!(login.status, StatusCode::OK);
    let login_body = login.json();
    assert_success_envelope(&login, &login_body, supplied_id);
    assert_response_omits(&login, &[LOGIN_SECRET, "credential_hash"]);
    let data = &login_body["data"];
    assert_eq!(
        object_keys(data),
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
    assert_eq!(data["permissions"], json!([]));
    assert_eq!(data["token_type"], "Bearer");
    assert_eq!(data["expires_in"], 86_400);
    assert_eq!(data["refresh_expires_in"], 1_296_000);
    assert_eq!(object_keys(&data["user"]), vec!["id", "name"]);
    assert_eq!(data["user"]["id"], user.id.to_string());
    assert_eq!(data["user"]["name"], "contract.user");
    assert_eq!(data["workspaces"], json!([]));
    assert!(data["defaultWorkspaceId"].is_null());
    let access = data["access_token"].as_str().unwrap();
    let refresh = data["refresh_token"].as_str().unwrap();
    assert!(!access.is_empty());
    assert!(!refresh.is_empty());
    assert_ne!(access, refresh);
    let access_claims = decode_token(access, "iam-api", common::TEST_JWT_SECRET);
    let refresh_claims = decode_token(refresh, "iam-refresh", common::TEST_JWT_SECRET);
    assert_eq!(access_claims.iss, "iam-api");
    assert_eq!(refresh_claims.iss, "iam-api");
    assert_eq!(access_claims.sub, user.id.to_string());
    assert_eq!(refresh_claims.sub, user.id.to_string());
    assert_eq!(access_claims.aud, "iam-api");
    assert_eq!(refresh_claims.aud, "iam-refresh");
    assert_eq!(access_claims.token_type, "access");
    assert_eq!(refresh_claims.token_type, "refresh");
    assert_eq!(access_claims.exp - access_claims.iat, 86_400);
    assert_eq!(refresh_claims.exp - refresh_claims.iat, 1_296_000);
    assert_ne!(access_claims.jti, refresh_claims.jti);

    let mut refreshed = Vec::new();
    for _ in 0..2 {
        let response = refresh_request(&router, refresh, &[("x-request-id", supplied_id)]).await;
        assert_eq!(response.status, StatusCode::OK);
        let body = response.json();
        assert_success_envelope(&response, &body, supplied_id);
        assert_response_omits(&response, &[LOGIN_SECRET, refresh]);
        assert_eq!(
            object_keys(&body["data"]),
            vec!["access_token", "expires_in", "token_type"]
        );
        assert_eq!(body["data"]["token_type"], "Bearer");
        assert_eq!(body["data"]["expires_in"], 86_400);
        assert!(body["data"].get("refresh_token").is_none());
        let new_access = body["data"]["access_token"].as_str().unwrap();
        assert_ne!(new_access, access);
        let claims = decode_token(new_access, "iam-api", common::TEST_JWT_SECRET);
        assert_eq!(claims.sub, user.id.to_string());
        assert_eq!(claims.token_type, "access");
        assert_eq!(claims.aud, "iam-api");
        assert_eq!(claims.exp - claims.iat, 86_400);
        refreshed.push(new_access.to_owned());
    }
    assert_ne!(refreshed[0], refreshed[1]);

    let access_as_refresh = refresh_request(&router, access, &[]).await;
    let body = assert_error(
        &access_as_refresh,
        StatusCode::UNAUTHORIZED,
        "AUTH.INVALID_REFRESH_TOKEN",
    );
    assert_eq!(body["message"], "invalid refresh token");
    assert_eq!(body["message"], "invalid refresh token");
    assert_response_omits(&access_as_refresh, &[access, refresh, LOGIN_SECRET]);

    let extra_field = request(
        &router,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({
            "username": "contract.user",
            "password": LOGIN_SECRET,
            "extra": true,
        })),
        &[],
    )
    .await;
    assert_error(&extra_field, StatusCode::BAD_REQUEST, "COMMON.BAD_REQUEST");
    assert_response_omits(&extra_field, &[LOGIN_SECRET]);

    let tenant_field = request(
        &router,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({
            "username": "contract.user",
            "password": LOGIN_SECRET,
            "tenant_id": user.id.to_string(),
        })),
        &[],
    )
    .await;
    assert_error(&tenant_field, StatusCode::BAD_REQUEST, "COMMON.BAD_REQUEST");
    assert_response_omits(&tenant_field, &[LOGIN_SECRET]);

    let missing_field = request(
        &router,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({"username": "contract.user"})),
        &[],
    )
    .await;
    assert_error(
        &missing_field,
        StatusCode::BAD_REQUEST,
        "COMMON.BAD_REQUEST",
    );

    for path in [
        "/api/v1/auth/register",
        "/api/v1/auth/logout",
        "/api/v1/auth/session",
    ] {
        let response = request(&router, Method::POST, path, None, None, &[]).await;
        assert_error(&response, StatusCode::NOT_FOUND, "COMMON.NOT_FOUND");
    }
    let wrong_method = request(&router, Method::GET, "/api/v1/auth/login", None, None, &[]).await;
    assert_error(
        &wrong_method,
        StatusCode::METHOD_NOT_ALLOWED,
        "COMMON.METHOD_NOT_ALLOWED",
    );
    let switch_without_auth = request(
        &router,
        Method::POST,
        "/api/v1/auth/switch-tenant",
        None,
        Some(json!({"tenant_id": user.id.to_string()})),
        &[],
    )
    .await;
    assert_error(
        &switch_without_auth,
        StatusCode::UNAUTHORIZED,
        "AUTH.AUTHENTICATION_REQUIRED",
    );
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn login_failures_are_uniform_and_do_not_leak(pool: PgPool) {
    let ids = common::ids();
    let state = common::state(pool, ids.clone());
    let active = create_user(&state, &ids, "active.failure", Some(LOGIN_SECRET)).await;
    create_user(&state, &ids, "no.credential", None).await;
    let disabled = create_user(&state, &ids, "disabled.failure", Some(LOGIN_SECRET)).await;
    disable_user(&state, &ids, &disabled).await;
    let credential_hash: String =
        sqlx::query_scalar("SELECT credential_hash FROM user_credentials WHERE user_id = $1")
            .bind(active.id.get())
            .fetch_one(&state.services.pool)
            .await
            .unwrap();
    let router = iam_api::build_router(state.clone(), HttpOptions::default()).unwrap();

    let cases = [
        ("missing.account", LOGIN_SECRET),
        ("no.credential", LOGIN_SECRET),
        ("active.failure", WRONG_SECRET),
        ("disabled.failure", LOGIN_SECRET),
        ("active.failure@example.com", LOGIN_SECRET),
    ];
    let mut baseline = None;
    for (username, credential) in cases {
        let response = login_request(&router, username, credential, &[]).await;
        let body = assert_error(
            &response,
            StatusCode::UNAUTHORIZED,
            "AUTH.INVALID_CREDENTIALS",
        );
        assert_eq!(body["message"], "invalid credentials");
        assert_eq!(body["message"], "invalid credentials");
        assert!(body["data"].is_null());
        assert_response_omits(
            &response,
            &[LOGIN_SECRET, WRONG_SECRET, &credential_hash, "eyJ"],
        );
        let mut stable = body;
        stable.as_object_mut().unwrap().remove("request_id");
        match &baseline {
            Some(expected) => assert_eq!(&stable, expected),
            None => baseline = Some(stable),
        }
    }
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn login_account_limit_is_normalized_and_precedes_credentials(pool: PgPool) {
    let ids = common::ids();
    let state = common::state(pool, ids.clone());
    create_user(&state, &ids, "limit.user", Some(LOGIN_SECRET)).await;
    let router = iam_api::build_router(state.clone(), HttpOptions::default()).unwrap();
    let usernames = [
        "limit.user",
        " LIMIT.USER ",
        "Limit.User",
        "limit.user ",
        " LIMIT.USER",
    ];

    for index in 0..10 {
        let response = login_request(
            &router,
            usernames[index % usernames.len()],
            WRONG_SECRET,
            &[],
        )
        .await;
        assert_eq!(response.status, StatusCode::UNAUTHORIZED);
    }
    let limited = login_request(&router, " LIMIT.USER ", LOGIN_SECRET, &[]).await;
    let body = assert_error(
        &limited,
        StatusCode::TOO_MANY_REQUESTS,
        "COMMON.RATE_LIMITED",
    );
    assert_eq!(body["message"], "login rate limit exceeded");
    let retry_after = limited
        .headers
        .get(header::RETRY_AFTER)
        .unwrap()
        .to_str()
        .unwrap()
        .parse::<u64>()
        .unwrap();
    assert!((1..=60).contains(&retry_after));
    assert_response_omits(&limited, &[LOGIN_SECRET, WRONG_SECRET, "eyJ"]);
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn login_ip_limit_ignores_untrusted_forwarded_for(pool: PgPool) {
    let ids = common::ids();
    let state = common::state(pool, ids);
    let router = iam_api::build_router(state, HttpOptions::default()).unwrap();

    for index in 0..30 {
        let forwarded = format!("198.51.100.{}", index + 1);
        let response = login_request(
            &router,
            &format!("ip.limit.{index}"),
            WRONG_SECRET,
            &[("x-forwarded-for", forwarded.as_str())],
        )
        .await;
        assert_eq!(response.status, StatusCode::UNAUTHORIZED);
    }
    let limited = login_request(
        &router,
        "ip.limit.final",
        WRONG_SECRET,
        &[("x-forwarded-for", "203.0.113.200")],
    )
    .await;
    assert_error(
        &limited,
        StatusCode::TOO_MANY_REQUESTS,
        "COMMON.RATE_LIMITED",
    );
    let retry_after = limited
        .headers
        .get(header::RETRY_AFTER)
        .unwrap()
        .to_str()
        .unwrap()
        .parse::<u64>()
        .unwrap();
    assert!((1..=60).contains(&retry_after));
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn protected_routes_require_valid_access_tokens_and_keep_default_deny(pool: PgPool) {
    let ids = common::ids();
    let state = common::state(pool, ids.clone());
    let user = create_user(&state, &ids, "protected.user", Some(LOGIN_SECRET)).await;
    let router = iam_api::build_router(state.clone(), HttpOptions::default()).unwrap();
    let (access, refresh) = login_tokens(&router, "protected.user", LOGIN_SECRET).await;
    let now = u64::try_from(Utc::now().timestamp()).unwrap();
    let expired = make_token(
        common::TEST_JWT_SECRET,
        &user.id.to_string(),
        "iam-api",
        "access",
        now - 120,
        now - 60,
    );
    let wrong_secret = make_token(
        WRONG_JWT_SECRET,
        &user.id.to_string(),
        "iam-api",
        "access",
        now,
        now + 86_400,
    );
    let wrong_audience = make_token(
        common::TEST_JWT_SECRET,
        &user.id.to_string(),
        "iam-refresh",
        "access",
        now,
        now + 86_400,
    );

    let valid = request(
        &router,
        Method::GET,
        "/api/v1/users",
        Some(&access),
        None,
        &[],
    )
    .await;
    assert_error(&valid, StatusCode::FORBIDDEN, "AUTH.PERMISSION_DENIED");
    assert_response_omits(&valid, &[access.as_str()]);

    let invalid_tokens = [
        ("", "no token"),
        ("forged-token", "plain forged token"),
        (expired.as_str(), "expired access token"),
        (wrong_secret.as_str(), "wrong signature"),
        (wrong_audience.as_str(), "wrong audience"),
        (refresh.as_str(), "refresh token as bearer"),
    ];
    for (token, label) in invalid_tokens {
        let response = if token.is_empty() {
            request(
                &router,
                Method::POST,
                "/api/v1/users",
                None,
                Some(json!({
                    "username": "forged.user",
                    "email": "forged.user@example.com",
                    "display_name": "forged"
                })),
                &[("x-user-id", &user.id.to_string()), ("x-platform", "true")],
            )
            .await
        } else {
            request(
                &router,
                Method::POST,
                "/api/v1/users",
                Some(token),
                Some(json!({
                    "username": format!("forged.user.{}", label.len()),
                    "email": format!("forged.user.{}@example.com", label.len()),
                    "display_name": "forged"
                })),
                &[("x-user-id", &user.id.to_string())],
            )
            .await
        };
        assert_error(
            &response,
            StatusCode::UNAUTHORIZED,
            "AUTH.AUTHENTICATION_REQUIRED",
        );
        if !token.is_empty() {
            assert_response_omits(&response, &[token, access.as_str(), refresh.as_str()]);
        }
    }
    let count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM users WHERE username <> 'platform.admin'")
            .fetch_one(&state.services.pool)
            .await
            .unwrap();
    assert_eq!(count, 1);
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn production_user_gate_precedes_tenant_selection_and_non_tenant_routes_ignore_header(
    pool: PgPool,
) {
    let ids = common::ids();
    let state = common::state(pool, ids.clone());
    let user = create_user(&state, &ids, "gated.user", Some(LOGIN_SECRET)).await;
    let router = iam_api::build_router(state.clone(), HttpOptions::default()).unwrap();
    let (access, _) = login_tokens(&router, "gated.user", LOGIN_SECRET).await;

    let invalid_token = request(
        &router,
        Method::GET,
        "/api/v1/tenant/members",
        Some("forged-token"),
        None,
        &[("x-tenant-id", "not-an-id")],
    )
    .await;
    assert_error(
        &invalid_token,
        StatusCode::UNAUTHORIZED,
        "AUTH.AUTHENTICATION_REQUIRED",
    );

    let malformed_header = request(
        &router,
        Method::GET,
        "/api/v1/tenant/members",
        Some(&access),
        None,
        &[("x-tenant-id", "not-an-id")],
    )
    .await;
    assert_error(
        &malformed_header,
        StatusCode::UNAUTHORIZED,
        "AUTH.AUTHENTICATION_REQUIRED",
    );

    let platform_with_header = request(
        &router,
        Method::GET,
        "/api/v1/users",
        Some(&access),
        None,
        &[("x-tenant-id", "not-an-id")],
    )
    .await;
    assert_error(
        &platform_with_header,
        StatusCode::FORBIDDEN,
        "AUTH.PERMISSION_DENIED",
    );

    disable_user(&state, &ids, &user).await;
    let disabled_malformed = request(
        &router,
        Method::GET,
        "/api/v1/tenant/members",
        Some(&access),
        None,
        &[("x-tenant-id", "not-an-id")],
    )
    .await;
    assert_error(
        &disabled_malformed,
        StatusCode::FORBIDDEN,
        "TENANT.ACCESS_DENIED",
    );
    let disabled_missing = request(
        &router,
        Method::GET,
        "/api/v1/tenant/members",
        Some(&access),
        None,
        &[],
    )
    .await;
    assert_error(
        &disabled_missing,
        StatusCode::FORBIDDEN,
        "TENANT.ACCESS_DENIED",
    );
    let disabled_platform = request(
        &router,
        Method::GET,
        "/api/v1/users",
        Some(&access),
        None,
        &[("x-tenant-id", "not-an-id")],
    )
    .await;
    assert_error(
        &disabled_platform,
        StatusCode::FORBIDDEN,
        "AUTH.PERMISSION_DENIED",
    );
    let count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM users WHERE username <> 'platform.admin'")
            .fetch_one(&state.services.pool)
            .await
            .unwrap();
    assert_eq!(count, 1);
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn unified_login_returns_workspaces_and_tenant_switch_scopes_tokens(pool: PgPool) {
    let ids = common::ids();
    let state = common::state(pool, ids.clone());
    let user = create_user(&state, &ids, "scoped.http.user", Some(LOGIN_SECRET)).await;
    let first = state
        .services
        .tenant
        .create(
            iam_api::NewTenant {
                code: "scoped-first".into(),
                name: "Scoped First".into(),
            },
            actor(&ids),
        )
        .await
        .unwrap();
    let second = state
        .services
        .tenant
        .create(
            iam_api::NewTenant {
                code: "scoped-second".into(),
                name: "Scoped Second".into(),
            },
            actor(&ids),
        )
        .await
        .unwrap();
    let disabled_tenant = state
        .services
        .tenant
        .create(
            iam_api::NewTenant {
                code: "scoped-disabled".into(),
                name: "Scoped Disabled".into(),
            },
            actor(&ids),
        )
        .await
        .unwrap();
    let disabled_member_tenant = state
        .services
        .tenant
        .create(
            iam_api::NewTenant {
                code: "scoped-member-disabled".into(),
                name: "Scoped Member Disabled".into(),
            },
            actor(&ids),
        )
        .await
        .unwrap();
    for tenant in [first.id, second.id, disabled_tenant.id] {
        state
            .services
            .member_commands
            .add_trusted(tenant, iam_api::NewMember { user_id: user.id }, actor(&ids))
            .await
            .unwrap();
    }
    let disabled_member = state
        .services
        .member_commands
        .add_trusted(
            disabled_member_tenant.id,
            iam_api::NewMember { user_id: user.id },
            actor(&ids),
        )
        .await
        .unwrap();
    state
        .services
        .member_commands
        .update_trusted(
            disabled_member_tenant.id,
            disabled_member.id,
            iam_api::MemberChanges {
                status: Some(iam_api::MemberStatus::Disabled),
            },
            actor(&ids),
        )
        .await
        .unwrap();
    state
        .services
        .tenant
        .update(
            disabled_tenant.id,
            iam_api::TenantChanges {
                status: Some(iam_api::TenantStatus::Disabled),
                ..Default::default()
            },
            actor(&ids),
        )
        .await
        .unwrap();
    let router = iam_api::build_router(state.clone(), HttpOptions::default()).unwrap();

    let login = login_request(&router, "scoped.http.user", LOGIN_SECRET, &[]).await;
    assert_eq!(login.status, StatusCode::OK);
    let login_body = login.json();
    let login_data = &login_body["data"];
    assert_eq!(login_data["permissions"], json!([]));
    assert_eq!(login_data["user"]["id"], user.id.to_string());
    assert_eq!(login_data["user"]["name"], "scoped.http.user");
    assert_eq!(
        login_data["defaultWorkspaceId"],
        format!("tenant:{}", first.id)
    );
    let workspaces = login_data["workspaces"].as_array().unwrap();
    assert_eq!(workspaces.len(), 2);
    assert_eq!(workspaces[0]["id"], format!("tenant:{}", first.id));
    assert_eq!(workspaces[0]["scope"], "TENANT");
    assert_eq!(workspaces[0]["tenantId"], first.id.to_string());
    assert_eq!(workspaces[0]["name"], "Scoped First");
    assert_eq!(
        object_keys(&workspaces[0]),
        vec!["id", "name", "scope", "tenantId"]
    );
    assert_eq!(workspaces[1]["id"], format!("tenant:{}", second.id));
    assert_eq!(workspaces[1]["scope"], "TENANT");
    assert_eq!(workspaces[1]["tenantId"], second.id.to_string());
    let unscoped_access = login_data["access_token"].as_str().unwrap().to_owned();
    let unscoped_refresh = login_data["refresh_token"].as_str().unwrap().to_owned();
    let unscoped_claims = decode_token(&unscoped_access, "iam-api", common::TEST_JWT_SECRET);
    let unscoped_refresh_claims =
        decode_token(&unscoped_refresh, "iam-refresh", common::TEST_JWT_SECRET);
    assert!(unscoped_claims.tenant_id.is_none());
    assert!(unscoped_refresh_claims.tenant_id.is_none());

    let unscoped_request = request(
        &router,
        Method::GET,
        "/api/v1/tenant/members",
        Some(&unscoped_access),
        None,
        &[],
    )
    .await;
    assert_error(
        &unscoped_request,
        StatusCode::UNAUTHORIZED,
        "AUTH.AUTHENTICATION_REQUIRED",
    );

    for target in [
        ids.next_id().unwrap(),
        disabled_tenant.id,
        disabled_member_tenant.id,
    ] {
        let denied = switch_tenant_request(&router, &unscoped_access, &target.to_string()).await;
        assert_error(&denied, StatusCode::FORBIDDEN, "TENANT.ACCESS_DENIED");
    }
    let malformed = switch_tenant_request(&router, &unscoped_access, "not-an-id").await;
    assert_error(&malformed, StatusCode::BAD_REQUEST, "COMMON.BAD_REQUEST");
    let malformed_shape = request(
        &router,
        Method::POST,
        "/api/v1/auth/switch-tenant",
        Some(&unscoped_access),
        Some(json!({"tenant_id": first.id.to_string(), "extra": true})),
        &[],
    )
    .await;
    assert_error(
        &malformed_shape,
        StatusCode::BAD_REQUEST,
        "COMMON.BAD_REQUEST",
    );

    let switched_response =
        switch_tenant_request(&router, &unscoped_access, &first.id.to_string()).await;
    assert_eq!(switched_response.status, StatusCode::OK);
    let switched_body = switched_response.json();
    let switched = &switched_body["data"];
    assert_eq!(
        object_keys(switched),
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
    assert_eq!(login_data["permissions"], json!([]));
    assert_eq!(switched["permissions"], json!([]));
    assert_eq!(
        switched["defaultWorkspaceId"],
        format!("tenant:{}", first.id)
    );
    assert_eq!(switched["user"], login_data["user"]);
    assert_eq!(switched["workspaces"], login_data["workspaces"]);
    let scoped_access = switched["access_token"].as_str().unwrap().to_owned();
    let scoped_refresh = switched["refresh_token"].as_str().unwrap().to_owned();
    let scoped_claims = decode_token(&scoped_access, "iam-api", common::TEST_JWT_SECRET);
    assert_eq!(
        scoped_claims.tenant_id.as_deref(),
        Some(first.id.to_string().as_str())
    );
    let refresh_claims = decode_token(&scoped_refresh, "iam-refresh", common::TEST_JWT_SECRET);
    assert_eq!(
        refresh_claims.tenant_id.as_deref(),
        Some(first.id.to_string().as_str())
    );

    let refreshed = refresh_request(&router, &scoped_refresh, &[]).await;
    assert_eq!(refreshed.status, StatusCode::OK);
    let refreshed_access = refreshed.json()["data"]["access_token"]
        .as_str()
        .unwrap()
        .to_owned();
    let refreshed_claims = decode_token(&refreshed_access, "iam-api", common::TEST_JWT_SECRET);
    assert_eq!(
        refreshed_claims.tenant_id.as_deref(),
        Some(first.id.to_string().as_str())
    );

    let tenant_route = request(
        &router,
        Method::GET,
        "/api/v1/tenant/members",
        Some(&scoped_access),
        None,
        &[("x-tenant-id", "not-an-id")],
    )
    .await;
    assert_error(
        &tenant_route,
        StatusCode::FORBIDDEN,
        "AUTH.PERMISSION_DENIED",
    );

    let switched_chained =
        switch_tenant_request(&router, &scoped_access, &second.id.to_string()).await;
    assert_eq!(switched_chained.status, StatusCode::OK);
    let chained_body = switched_chained.json();
    assert_eq!(
        chained_body["data"]["defaultWorkspaceId"],
        format!("tenant:{}", second.id)
    );
    assert_eq!(chained_body["data"]["workspaces"], login_data["workspaces"]);
    let second_claims = decode_token(
        chained_body["data"]["access_token"].as_str().unwrap(),
        "iam-api",
        common::TEST_JWT_SECRET,
    );
    assert_eq!(
        second_claims.tenant_id.as_deref(),
        Some(second.id.to_string().as_str())
    );
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn auth_responses_carry_active_workspace_permission_codes(pool: PgPool) {
    let ids = common::ids();
    let state = common::state(pool, ids.clone());
    let user = create_user(&state, &ids, "permission.codes", Some(LOGIN_SECRET)).await;
    let role = state
        .services
        .role
        .create_platform(
            iam_api::NewRole {
                code: "permission_snapshot".into(),
                name: "Permission Snapshot".into(),
                description: None,
            },
            actor(&ids),
        )
        .await
        .unwrap();
    state
        .services
        .role
        .grant_permissions_for_platform(
            role.id,
            &["platform:user:read".into(), "platform:tenant:read".into()],
            actor(&ids),
        )
        .await
        .unwrap();
    state
        .services
        .role
        .assign_platform_user_role(user.id, role.id, actor(&ids))
        .await
        .unwrap();

    let tenant = state
        .services
        .tenant
        .create(
            iam_api::NewTenant {
                code: "permission-tenant".into(),
                name: "Permission Tenant".into(),
            },
            actor(&ids),
        )
        .await
        .unwrap();
    state
        .services
        .member_commands
        .add_trusted(
            tenant.id,
            iam_api::NewMember { user_id: user.id },
            actor(&ids),
        )
        .await
        .unwrap();
    state.services.role.sync_system_roles().await.unwrap();
    state
        .services
        .role
        .bootstrap_tenant_admin(tenant.id, user.id)
        .await
        .unwrap();

    let router = iam_api::build_router(state.clone(), HttpOptions::default()).unwrap();

    let login = login_request(&router, "permission.codes", LOGIN_SECRET, &[]).await;
    assert_eq!(login.status, StatusCode::OK);
    let login_body = login.json();
    let login_data = &login_body["data"];
    assert_eq!(
        login_data["permissions"],
        json!(["platform:tenant:read", "platform:user:read"])
    );
    let access = login_data["access_token"].as_str().unwrap().to_owned();

    let switched = switch_tenant_request(&router, &access, &tenant.id.to_string()).await;
    assert_eq!(switched.status, StatusCode::OK);
    let switched_body = switched.json();
    let tenant_codes = switched_body["data"]["permissions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|code| code.as_str().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(
        tenant_codes,
        vec![
            "iam:member:read",
            "iam:member:write",
            "iam:overview:read",
            "iam:permission:grant",
            "iam:permission:read",
            "iam:permission:revoke",
            "iam:role:assign",
            "iam:role:create",
            "iam:role:delete",
            "iam:role:read",
            "iam:role:update",
        ]
    );

    let loaded = state.services.role.get_platform(role.id).await.unwrap();
    state
        .services
        .role
        .update_platform(
            role.id,
            iam_api::RoleChanges {
                name: None,
                description: None,
                status: Some(iam_api::RoleStatus::Disabled),
                version: loaded.version,
            },
            actor(&ids),
        )
        .await
        .unwrap();
    let disabled_login = login_request(&router, "permission.codes", LOGIN_SECRET, &[]).await;
    assert_eq!(disabled_login.status, StatusCode::OK);
    let disabled_body = disabled_login.json();
    assert_eq!(disabled_body["data"]["permissions"], json!([]));
    assert_eq!(
        disabled_body["data"]["workspaces"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn login_context_reports_active_platform_role_without_requiring_tenant_membership(
    pool: PgPool,
) {
    let ids = common::ids();
    let state = common::state(pool, ids.clone());
    let user = create_user(&state, &ids, "context.platform", Some(LOGIN_SECRET)).await;
    let role = state
        .services
        .role
        .create_platform(
            iam_api::NewRole {
                code: "context_platform".into(),
                name: "Context Platform".into(),
                description: None,
            },
            actor(&ids),
        )
        .await
        .unwrap();
    state
        .services
        .role
        .assign_platform_user_role(user.id, role.id, actor(&ids))
        .await
        .unwrap();
    let router = iam_api::build_router(state.clone(), HttpOptions::default()).unwrap();

    let login = login_request(&router, "context.platform", LOGIN_SECRET, &[]).await;
    assert_eq!(login.status, StatusCode::OK);
    let body = login.json();
    assert_eq!(
        body["data"]["workspaces"],
        json!([{
            "id": "platform",
            "scope": "PLATFORM",
            "name": "平台管理中心"
        }])
    );
    assert_eq!(body["data"]["defaultWorkspaceId"], "platform");
    assert_eq!(body["data"]["permissions"], json!([]));
    let access = body["data"]["access_token"].as_str().unwrap();
    let access_claims = decode_token(access, "iam-api", common::TEST_JWT_SECRET);
    assert!(access_claims.tenant_id.is_none());

    state
        .services
        .role
        .unassign_platform_user_role(user.id, role.id, actor(&ids))
        .await
        .unwrap();
    let login_after_unassign = login_request(&router, "context.platform", LOGIN_SECRET, &[]).await;
    assert_eq!(login_after_unassign.status, StatusCode::OK);
    let after_unassign = login_after_unassign.json();
    assert_eq!(after_unassign["data"]["workspaces"], json!([]));
    assert!(after_unassign["data"]["defaultWorkspaceId"].is_null());
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn subject_limit_precedes_authorization_and_invalid_auth_does_not_consume_it(pool: PgPool) {
    let ids = common::ids();
    let harness = platform_harness_with_options(
        pool,
        ids,
        &["platform:user:read"],
        HttpOptions {
            subject_rate: 1,
            ip_rate: 100,
            ..Default::default()
        },
    );
    let invalid = request(
        &harness.router,
        Method::GET,
        "/api/v1/users",
        Some("forged-platform-token"),
        None,
        &[],
    )
    .await;
    assert_error(
        &invalid,
        StatusCode::UNAUTHORIZED,
        "AUTH.AUTHENTICATION_REQUIRED",
    );
    assert!(harness.authorized.lock().unwrap().is_empty());

    let allowed = request(
        &harness.router,
        Method::GET,
        "/api/v1/users",
        Some(PLATFORM_TOKEN),
        None,
        &[],
    )
    .await;
    assert_eq!(allowed.status, StatusCode::OK);
    assert_eq!(harness.authorized.lock().unwrap().len(), 1);

    let limited = request(
        &harness.router,
        Method::GET,
        "/api/v1/users",
        Some(PLATFORM_TOKEN),
        None,
        &[],
    )
    .await;
    assert_error(
        &limited,
        StatusCode::TOO_MANY_REQUESTS,
        "COMMON.RATE_LIMITED",
    );
    assert_eq!(harness.authorized.lock().unwrap().len(), 1);
}

#[derive(Clone)]
struct Capture(Arc<Mutex<Vec<u8>>>);

static GLOBAL_CAPTURE: OnceLock<Capture> = OnceLock::new();

fn global_capture() -> Capture {
    let capture = GLOBAL_CAPTURE
        .get_or_init(|| Capture(Arc::new(Mutex::new(Vec::new()))))
        .clone();
    let _ = tracing_subscriber::fmt()
        .with_env_filter("trace")
        .with_ansi(false)
        .with_writer(capture.clone())
        .try_init();
    capture
}

impl<'a> MakeWriter<'a> for Capture {
    type Writer = Capture;

    fn make_writer(&'a self) -> Self::Writer {
        self.clone()
    }
}

impl io::Write for Capture {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buffer);
        Ok(buffer.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn authentication_sentinels_do_not_reach_logs_audit_or_error_responses(pool: PgPool) {
    let ids = common::ids();
    let services = Arc::new(Services::new(
        pool.clone(),
        ids.clone(),
        SecretString::from(JWT_SENTINEL.to_owned()),
        10_000,
    ));
    let state = AppState { services };
    create_user(&state, &ids, "sentinel.user", Some(LOGIN_SENTINEL)).await;
    let audit_before: i64 = sqlx::query_scalar("SELECT count(*) FROM audit_events")
        .fetch_one(&pool)
        .await
        .unwrap();
    let router = iam_api::build_router(state, HttpOptions::default()).unwrap();

    let capture = global_capture();
    let log_start = capture.0.lock().unwrap().len();
    let failed = login_request(&router, "sentinel.user", WRONG_SENTINEL, &[]).await;
    assert_error(
        &failed,
        StatusCode::UNAUTHORIZED,
        "AUTH.INVALID_CREDENTIALS",
    );
    assert_response_omits(&failed, &[LOGIN_SENTINEL, WRONG_SENTINEL, JWT_SENTINEL]);

    let login = login_request(&router, "sentinel.user", LOGIN_SENTINEL, &[]).await;
    assert_eq!(login.status, StatusCode::OK);
    let body = login.json();
    let access = body["data"]["access_token"].as_str().unwrap().to_owned();
    let refresh = body["data"]["refresh_token"].as_str().unwrap().to_owned();

    let refresh_ok = refresh_request(&router, &refresh, &[]).await;
    assert_eq!(refresh_ok.status, StatusCode::OK);
    let new_access = refresh_ok.json()["data"]["access_token"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_ne!(new_access, access);

    let refresh_bad = refresh_request(&router, &access, &[]).await;
    assert_error(
        &refresh_bad,
        StatusCode::UNAUTHORIZED,
        "AUTH.INVALID_REFRESH_TOKEN",
    );
    let protected_bad = request(
        &router,
        Method::GET,
        "/api/v1/users",
        Some(&refresh),
        None,
        &[],
    )
    .await;
    assert_error(
        &protected_bad,
        StatusCode::UNAUTHORIZED,
        "AUTH.AUTHENTICATION_REQUIRED",
    );
    let protected_valid = request(
        &router,
        Method::GET,
        "/api/v1/users",
        Some(&access),
        None,
        &[],
    )
    .await;
    assert_error(
        &protected_valid,
        StatusCode::FORBIDDEN,
        "AUTH.PERMISSION_DENIED",
    );

    for response in [&failed, &refresh_bad, &protected_bad] {
        assert_response_omits(
            response,
            &[
                JWT_SENTINEL,
                LOGIN_SENTINEL,
                WRONG_SENTINEL,
                &access,
                &refresh,
                &new_access,
            ],
        );
    }
    let logs = String::from_utf8(capture.0.lock().unwrap()[log_start..].to_vec()).unwrap();
    assert!(logs.contains("authentication.login_succeeded"));
    assert!(logs.contains("authentication.refresh_succeeded"));
    for sentinel in [
        JWT_SENTINEL,
        LOGIN_SENTINEL,
        WRONG_SENTINEL,
        &access,
        &refresh,
        &new_access,
    ] {
        assert!(!logs.contains(sentinel), "log leaked sensitive sentinel");
    }
    let audit_after: i64 = sqlx::query_scalar("SELECT count(*) FROM audit_events")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(audit_after, audit_before);
    let audit_data: String = sqlx::query_scalar(
            "SELECT COALESCE(string_agg(COALESCE(before_data::text, '') || COALESCE(after_data::text, ''), ' '), '') FROM audit_events",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
    for sentinel in [
        JWT_SENTINEL,
        LOGIN_SENTINEL,
        WRONG_SENTINEL,
        &access,
        &refresh,
    ] {
        assert!(!audit_data.contains(sentinel));
    }
}
