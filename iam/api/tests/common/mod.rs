#![allow(dead_code)]

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{HeaderMap, Method, Request, StatusCode, header},
};
use iam_api::{AppState, Services, build_router_with_security};
use iam_database::PgPool;
use iam_http::HttpOptions;
use iam_http::{
    IdentityEvidence, Principal, Security, SecurityBackend, SecurityError, SnowflakeGenerator,
    SnowflakeId,
};
use secrecy::SecretString;
use serde_json::Value;
use std::{
    collections::HashSet,
    sync::{Arc, Mutex},
};
use tower::ServiceExt;

pub const PLATFORM_TOKEN: &str = "TEST-PLATFORM-TOKEN";
pub const TENANT_TOKEN: &str = "TEST-TENANT-TOKEN";
pub const CREDENTIAL_SEGMENT: &str = "credentials/password";
pub const TEST_JWT_SECRET: &str = "unit-test-only-jwt-secret-7f58c83ae0d34f0fa1a834aa4e625035";

#[derive(Clone, Copy)]
enum TokenKind {
    Platform,
    Tenant,
}

#[derive(Clone)]
pub struct TestBackend {
    kind: TokenKind,
    user_id: SnowflakeId,
    allowed: Arc<HashSet<String>>,
    authorized: Arc<Mutex<Vec<String>>>,
    membership: Option<(SnowflakeId, SnowflakeId)>,
}

impl TestBackend {
    fn new(kind: TokenKind, allowed: &[&str]) -> Self {
        let ids = SnowflakeGenerator::new(41).unwrap();
        Self {
            kind,
            user_id: ids.next_id().unwrap(),
            allowed: Arc::new(allowed.iter().map(|value| (*value).to_owned()).collect()),
            authorized: Arc::new(Mutex::new(Vec::new())),
            membership: None,
        }
    }

    fn with_membership(
        user_id: SnowflakeId,
        allowed: &[&str],
        tenant_id: SnowflakeId,
        member_id: SnowflakeId,
    ) -> Self {
        Self {
            kind: TokenKind::Tenant,
            user_id,
            allowed: Arc::new(allowed.iter().map(|value| (*value).to_owned()).collect()),
            authorized: Arc::new(Mutex::new(Vec::new())),
            membership: Some((tenant_id, member_id)),
        }
    }
}

impl SecurityBackend for TestBackend {
    async fn authenticate(&self, bearer: Option<&str>) -> Result<IdentityEvidence, SecurityError> {
        let valid = match self.kind {
            TokenKind::Platform => bearer == Some(PLATFORM_TOKEN),
            TokenKind::Tenant => bearer == Some(TENANT_TOKEN),
        };
        if !valid {
            return Err(SecurityError::Unauthorized);
        }
        Ok(IdentityEvidence {
            user_id: self.user_id,
            tenant_id: self.membership.map(|(tenant_id, _)| tenant_id),
            internal: false,
        })
    }

    async fn validate_user(&self, _: SnowflakeId) -> Result<(), SecurityError> {
        Ok(())
    }

    async fn platform_access(&self, user_id: SnowflakeId) -> Result<(), SecurityError> {
        if matches!(self.kind, TokenKind::Platform) && user_id == self.user_id {
            Ok(())
        } else {
            Err(SecurityError::Forbidden)
        }
    }

    async fn membership(
        &self,
        user: SnowflakeId,
        tenant: SnowflakeId,
    ) -> Result<SnowflakeId, SecurityError> {
        self.membership
            .filter(|_| user == self.user_id)
            .filter(|(tenant_id, _)| *tenant_id == tenant)
            .map(|(_, member_id)| member_id)
            .ok_or(SecurityError::TenantDenied)
    }

    async fn authorize(&self, _: &Principal, permission: &str) -> Result<(), SecurityError> {
        self.authorized.lock().unwrap().push(permission.to_owned());
        if self.allowed.contains(permission) {
            Ok(())
        } else {
            Err(SecurityError::Forbidden)
        }
    }
}

pub struct Harness {
    pub state: AppState,
    pub router: Router,
    pub authorized: Arc<Mutex<Vec<String>>>,
}

pub fn ids() -> Arc<SnowflakeGenerator> {
    Arc::new(SnowflakeGenerator::new(42).unwrap())
}

pub fn state(pool: PgPool, ids: Arc<SnowflakeGenerator>) -> AppState {
    AppState {
        services: services(pool, ids),
    }
}

pub fn services(pool: PgPool, ids: Arc<SnowflakeGenerator>) -> Arc<Services> {
    Arc::new(Services::new(
        pool,
        ids,
        SecretString::from(TEST_JWT_SECRET.to_owned()),
        10_000,
    ))
}

pub fn platform_harness(pool: PgPool, ids: Arc<SnowflakeGenerator>, allowed: &[&str]) -> Harness {
    platform_harness_with_options(pool, ids, allowed, HttpOptions::default())
}

pub fn platform_harness_with_options(
    pool: PgPool,
    ids: Arc<SnowflakeGenerator>,
    allowed: &[&str],
    options: HttpOptions,
) -> Harness {
    harness(
        TestBackend::new(TokenKind::Platform, allowed),
        pool,
        ids,
        options,
    )
}

pub fn tenant_harness(pool: PgPool, ids: Arc<SnowflakeGenerator>, allowed: &[&str]) -> Harness {
    harness(
        TestBackend::new(TokenKind::Tenant, allowed),
        pool,
        ids,
        HttpOptions::default(),
    )
}

pub fn tenant_member_harness(
    pool: PgPool,
    ids: Arc<SnowflakeGenerator>,
    allowed: &[&str],
    user_id: SnowflakeId,
    tenant_id: SnowflakeId,
    member_id: SnowflakeId,
) -> Harness {
    harness(
        TestBackend::with_membership(user_id, allowed, tenant_id, member_id),
        pool,
        ids,
        HttpOptions::default(),
    )
}

fn harness(
    backend: TestBackend,
    pool: PgPool,
    ids: Arc<SnowflakeGenerator>,
    options: HttpOptions,
) -> Harness {
    let authorized = backend.authorized.clone();
    let security = Arc::new(Security::new(backend));
    let state = state(pool, ids);
    let router = build_router_with_security(state.clone(), options, security).unwrap();
    Harness {
        state,
        router,
        authorized,
    }
}

pub struct TestResponse {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: Vec<u8>,
}

impl TestResponse {
    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap()
    }

    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

pub async fn request(
    router: &Router,
    method: Method,
    uri: &str,
    bearer: Option<&str>,
    body: Option<Value>,
    extra_headers: &[(&str, &str)],
) -> TestResponse {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(token) = bearer {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    if body.is_some() {
        builder = builder.header(header::CONTENT_TYPE, "application/json");
    }
    for (name, value) in extra_headers {
        builder = builder.header(*name, *value);
    }
    let body = match body {
        Some(value) => Body::from(serde_json::to_vec(&value).unwrap()),
        None => Body::empty(),
    };
    let response = router
        .clone()
        .oneshot(builder.body(body).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let headers = response.headers().clone();
    let body = to_bytes(response.into_body(), 1024 * 1024)
        .await
        .unwrap()
        .to_vec();
    TestResponse {
        status,
        headers,
        body,
    }
}

pub fn error_code(response: &TestResponse) -> String {
    response.json()["code"].as_str().unwrap().to_owned()
}

pub fn assert_success(response: &TestResponse, paginated: bool) {
    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(response.headers[header::CONTENT_TYPE], "application/json");
    let body = response.json();
    assert_eq!(body["code"], 200);
    assert_eq!(body["message"], "success");
    assert_eq!(
        body.as_object().unwrap().len(),
        if paginated { 5 } else { 4 }
    );
    assert_eq!(
        body["request_id"],
        response.headers["x-request-id"].to_str().unwrap()
    );
    if paginated {
        assert!(body["data"].is_array());
        assert!(body["pagination"].is_object());
    }
}

pub fn assert_error_envelope(response: &TestResponse, status: StatusCode, code: &str) {
    assert_eq!(response.status, status);
    let body = response.json();
    assert_eq!(body.as_object().unwrap().len(), 4);
    assert_eq!(body["code"], code);
    assert!(body["message"].is_string());
    assert!(body["data"].is_null());
    assert_eq!(
        body["request_id"],
        response.headers["x-request-id"].to_str().unwrap()
    );
}

pub fn json_body(value: Value) -> Value {
    value
}
