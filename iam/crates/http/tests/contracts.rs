use axum::{
    Extension, Json, Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode},
    routing::{get, post},
};
use iam_http::{ApiJson, ApiPath, ApiQuery, AppError, HttpOptions, Success, policy_route, protect};
use iam_http::{DenyAll, RequestContext, RequestId, RoutePolicy, Security};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{sync::Arc, time::Duration};
use tower::ServiceExt;

async fn payload(response: axum::response::Response) -> Value {
    serde_json::from_slice(&to_bytes(response.into_body(), 65536).await.unwrap()).unwrap()
}
#[derive(Deserialize)]
struct Input {
    name: String,
}
fn app(options: HttpOptions) -> Router {
    let security = Arc::new(Security::new(DenyAll));
    let route = policy_route(
        get(|| async {
            panic!("SECRET_PANIC_SENTINEL");
            #[allow(unreachable_code)]
            StatusCode::OK
        }),
        security.clone(),
        RoutePolicy::Public,
        "",
    );
    let router =
        iam_http::PolicyRouter::new()
            .route("/panic", route)
            .route(
                "/ok",
                policy_route(
                    get(|Extension(context): Extension<RequestContext>| async move {
                        Json(Success::new(json!({"ok":true}), context.request_id))
                    }),
                    security.clone(),
                    RoutePolicy::Public,
                    "",
                ),
            )
            .route(
                "/json",
                policy_route(
                    post(|ApiJson(input): ApiJson<Input>| async move {
                        Json(json!({"name":input.name}))
                    }),
                    security.clone(),
                    RoutePolicy::Public,
                    "",
                ),
            )
            .route(
                "/query",
                policy_route(
                    get(|ApiQuery(input): ApiQuery<Input>| async move { input.name }),
                    security.clone(),
                    RoutePolicy::Public,
                    "",
                ),
            )
            .route(
                "/path/{id}",
                policy_route(
                    get(|ApiPath(_): ApiPath<u64>| async { StatusCode::NO_CONTENT }),
                    security.clone(),
                    RoutePolicy::Public,
                    "",
                ),
            )
            .route(
                "/slow",
                policy_route(
                    get(|| async {
                        tokio::time::sleep(Duration::from_millis(50)).await;
                        StatusCode::OK
                    }),
                    security.clone(),
                    RoutePolicy::Public,
                    "",
                ),
            )
            .route(
                "/private",
                policy_route(
                    get(|| async {
                        panic!("protected handler executed");
                        #[allow(unreachable_code)]
                        StatusCode::OK
                    }),
                    security,
                    RoutePolicy::Tenant,
                    "test.read",
                ),
            );
    protect(router, options).unwrap()
}
#[tokio::test]
async fn errors_ids_and_headers() {
    let router = app(HttpOptions {
        timeout: Duration::from_millis(10),
        ..HttpOptions::default()
    });
    for (path, method, status) in [
        ("/missing", "GET", 404),
        ("/ok", "POST", 405),
        ("/panic", "GET", 500),
        ("/slow", "GET", 504),
        ("/private", "GET", 401),
        ("/query", "GET", 400),
        ("/path/nope", "GET", 400),
    ] {
        let response = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri(path)
                    .method(method)
                    .header("x-request-id", "forged")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status().as_u16(), status, "{path}");
        assert_eq!(response.headers()["content-type"], "application/json");
        assert_eq!(response.headers()["x-content-type-options"], "nosniff");
        let id = response.headers()["x-request-id"]
            .to_str()
            .unwrap()
            .to_owned();
        assert_ne!(id, "forged");
        assert_eq!(
            id.parse::<RequestId>().unwrap().as_uuid().get_version_num(),
            7
        );
        if status == 405 {
            assert!(response.headers().contains_key("allow"));
        }
        let body = payload(response).await;
        assert_eq!(body["request_id"], id);
        assert_eq!(body.as_object().unwrap().len(), 4);
        assert_eq!(body["data"], Value::Null);
        assert!(body["message"].is_string());
        assert!(body["code"].is_string());
        assert!(!body.to_string().contains("SECRET_PANIC_SENTINEL"));
    }
    let response = router
        .oneshot(Request::builder().uri("/ok").body(Body::empty()).unwrap())
        .await
        .unwrap();
    let id = response.headers()["x-request-id"]
        .to_str()
        .unwrap()
        .to_owned();
    assert_eq!(payload(response).await["request_id"], id);
}

#[tokio::test]
async fn json_rejections_limits_and_preflight() {
    let router = app(HttpOptions {
        body_limit: 32,
        cors_origins: vec!["https://client.example".into()],
        ..HttpOptions::default()
    });
    for (body, content_type, status) in [
        ("{}", "text/plain", 415),
        ("{", "application/json", 400),
        (
            "{\"name\":\"abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyz\"}",
            "application/json",
            413,
        ),
    ] {
        let response = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/json")
                    .method("POST")
                    .header("content-type", content_type)
                    .body(Body::from(body))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status().as_u16(), status);
    }
    let stream = futures_util::stream::iter([
        Ok::<_, std::io::Error>("{\"name\":\""),
        Ok("abcdefghijklmnopqrstuvwxyzabcdefghijklmnopqrstuvwxyz\"}"),
    ]);
    let response = router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/json")
                .method("POST")
                .header("content-type", "application/json")
                .body(Body::from_stream(stream))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::PAYLOAD_TOO_LARGE);
    let response = router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/private")
                .method("OPTIONS")
                .header("origin", "https://client.example")
                .header("access-control-request-method", "GET")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers()["access-control-allow-origin"],
        "https://client.example"
    );
    let response = router
        .oneshot(
            Request::builder()
                .uri("/ok")
                .header("origin", "https://evil.example")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert!(
        !response
            .headers()
            .contains_key("access-control-allow-origin")
    );
}
#[tokio::test]
async fn rate_limit_is_problem_with_retry_after() {
    let router = app(HttpOptions {
        ip_rate: 1,
        ..HttpOptions::default()
    });
    let req = || Request::builder().uri("/ok").body(Body::empty()).unwrap();
    assert_eq!(
        router.clone().oneshot(req()).await.unwrap().status(),
        StatusCode::OK
    );
    let response = router.oneshot(req()).await.unwrap();
    assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(response.headers()["retry-after"], "1");
    assert_eq!(payload(response).await["code"], "COMMON.RATE_LIMITED");
}
#[tokio::test]
async fn response_status_and_patch_contract() {
    let id = "0190f5b2-3c4d-7e5f-8a6b-7c8d9e0f1a2b".parse().unwrap();
    let e = AppError::Validation(vec![iam_http::FieldError {
        field: "name".into(),
        code: "REQUIRED".into(),
        message: "Name is required".into(),
    }])
    .with_request_id(Some(id));
    assert_eq!(e.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert!(payload(e).await.get("errors").is_none());
    let router = protect(
        iam_http::PolicyRouter::new().route(
            "/empty",
            policy_route(
                get(|Extension(context): Extension<RequestContext>| async move {
                    Json(Success::empty(context.request_id))
                }),
                Arc::new(Security::new(DenyAll)),
                RoutePolicy::Public,
                "",
            ),
        ),
        HttpOptions::default(),
    )
    .unwrap();
    let r = router
        .oneshot(
            Request::builder()
                .uri("/empty")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(r.status(), StatusCode::OK);
    assert_eq!(payload(r).await["data"], Value::Null);
}
#[tokio::test]
async fn all_protected_classes_deny_and_public_is_explicit() {
    for policy in [
        RoutePolicy::Authenticated,
        RoutePolicy::Platform,
        RoutePolicy::Tenant,
        RoutePolicy::Internal,
    ] {
        let router = protect(
            iam_http::PolicyRouter::new().route(
                "/route",
                policy_route(
                    get(|| async { StatusCode::OK }),
                    Arc::new(Security::new(DenyAll)),
                    policy,
                    "test.read",
                ),
            ),
            HttpOptions::default(),
        )
        .unwrap();
        let r = router
            .oneshot(
                Request::builder()
                    .uri("/route")
                    .header("authorization", "Bearer forged")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(r.headers()["www-authenticate"], "Bearer");
    }
}
#[tokio::test]
async fn concurrent_request_ids_are_unique_uuid_v7() {
    let called = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let counter = called.clone();
    let router = protect(
        iam_http::PolicyRouter::new().route(
            "/route",
            policy_route(
                get(move || {
                    let counter = counter.clone();
                    async move {
                        counter.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        StatusCode::OK
                    }
                }),
                Arc::new(Security::new(DenyAll)),
                RoutePolicy::Public,
                "",
            ),
        ),
        HttpOptions::default(),
    )
    .unwrap();
    let requests = (0..20).map(|_| {
        let r = router.clone();
        async move {
            let response = r
                .oneshot(
                    Request::builder()
                        .uri("/route")
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            response.headers()["x-request-id"]
                .to_str()
                .unwrap()
                .to_owned()
        }
    });
    let values = futures_util::future::join_all(requests).await;
    assert!(values.iter().all(|id| {
        id.parse::<RequestId>()
            .is_ok_and(|parsed| parsed.as_uuid().get_version_num() == 7)
    }));
    assert_eq!(
        values
            .into_iter()
            .collect::<std::collections::HashSet<_>>()
            .len(),
        20
    );
    assert_eq!(called.load(std::sync::atomic::Ordering::Relaxed), 20);
}
#[tokio::test]
async fn verified_contexts_subject_budget_and_authorization_order() {
    use iam_http::{
        IdentityEvidence, Principal, SecurityBackend, SecurityError, SnowflakeId, TenantContext,
    };
    use std::sync::Mutex;
    struct Backend(Arc<Mutex<Vec<&'static str>>>);
    impl SecurityBackend for Backend {
        async fn authenticate(
            &self,
            bearer: Option<&str>,
        ) -> Result<IdentityEvidence, SecurityError> {
            self.0.lock().unwrap().push("authentication");
            let (id, tenant_id) = match bearer {
                Some("first") => ("1", Some("3")),
                Some("second") => ("2", Some("4")),
                Some("no-tenant") => ("1", None),
                _ => return Err(SecurityError::Unauthorized),
            };
            Ok(IdentityEvidence {
                user_id: id.parse().unwrap(),
                tenant_id: tenant_id.map(|id| id.parse().unwrap()),
                internal: false,
            })
        }
        async fn validate_user(&self, _: SnowflakeId) -> Result<(), SecurityError> {
            self.0.lock().unwrap().push("user");
            Ok(())
        }
        async fn platform_access(&self, _: SnowflakeId) -> Result<(), SecurityError> {
            Err(SecurityError::Forbidden)
        }
        async fn membership(
            &self,
            user: SnowflakeId,
            tenant: SnowflakeId,
        ) -> Result<SnowflakeId, SecurityError> {
            self.0.lock().unwrap().push("tenant");
            if tenant.get() != user.get() + 2 {
                return Err(SecurityError::TenantDenied);
            }
            SnowflakeId::try_from(user.get() + 10).map_err(|_| SecurityError::TenantDenied)
        }
        async fn authorize(&self, _: &Principal, _: &str) -> Result<(), SecurityError> {
            self.0.lock().unwrap().push("authorization");
            Ok(())
        }
    }
    let calls = Arc::new(Mutex::new(Vec::new()));
    let verifier = Arc::new(Security::new(Backend(calls.clone())));
    let handler_calls = calls.clone();
    let handler = move |Extension(ctx): Extension<TenantContext>| {
        let calls = handler_calls.clone();
        async move {
            calls.lock().unwrap().push("handler");
            Json(json!({"tenant":ctx.tenant_id(),"user":ctx.identity().user_id()}))
        }
    };
    let router = protect(
        iam_http::PolicyRouter::new()
            .route(
                "/a",
                policy_route(
                    get(handler.clone()),
                    verifier.clone(),
                    RoutePolicy::Tenant,
                    "read",
                ),
            )
            .route(
                "/b",
                policy_route(get(handler), verifier, RoutePolicy::Tenant, "read"),
            ),
        HttpOptions {
            subject_rate: 1,
            ..Default::default()
        },
    )
    .unwrap();
    let req = |path, token| {
        Request::builder()
            .uri(path)
            .header("authorization", token)
            .body(Body::empty())
            .unwrap()
    };
    let missing_scope = router
        .clone()
        .oneshot(req("/a", "Bearer no-tenant"))
        .await
        .unwrap();
    assert_eq!(missing_scope.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(*calls.lock().unwrap(), vec!["authentication", "user"]);
    calls.lock().unwrap().clear();
    let response = router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/a")
                .header("authorization", "Bearer first")
                .header("x-tenant-id", "99")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(payload(response).await["tenant"], "3");
    assert_eq!(
        *calls.lock().unwrap(),
        vec![
            "authentication",
            "user",
            "tenant",
            "authorization",
            "handler"
        ]
    );
    calls.lock().unwrap().clear();
    let response = router
        .clone()
        .oneshot(req("/b", "Bearer first"))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(
        *calls.lock().unwrap(),
        vec!["authentication", "user", "tenant"]
    );
    let response = router.oneshot(req("/b", "Bearer second")).await.unwrap();
    let body = payload(response).await;
    assert_eq!(body["tenant"], "4");
    assert_eq!(body["user"], "2");
}
#[tokio::test]
async fn creation_and_async_statuses_use_success_envelopes() {
    for status in [StatusCode::OK] {
        let router = protect(
            iam_http::PolicyRouter::new().route(
                "/action",
                policy_route(
                    post(
                        move |Extension(ctx): Extension<RequestContext>| async move {
                            (
                                status,
                                Json(Success::new(json!({"accepted":true}), ctx.request_id)),
                            )
                        },
                    ),
                    Arc::new(Security::new(DenyAll)),
                    RoutePolicy::Public,
                    "",
                ),
            ),
            HttpOptions::default(),
        )
        .unwrap();
        let response = router
            .oneshot(
                Request::builder()
                    .uri("/action")
                    .method("POST")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), status);
        assert!(payload(response).await.get("data").is_some());
    }
}

#[tokio::test]
async fn authentication_precedes_tenant_scope_checks() {
    let router = app(HttpOptions::default());
    let response = router
        .oneshot(
            Request::builder()
                .uri("/private")
                .header("x-tenant-id", "invalid")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn user_validation_precedes_membership() {
    use iam_http::{IdentityEvidence, Principal, SecurityBackend, SecurityError, SnowflakeId};
    use std::sync::Mutex;

    #[derive(Clone)]
    struct Backend(Arc<Mutex<Vec<&'static str>>>);
    impl SecurityBackend for Backend {
        async fn authenticate(&self, _: Option<&str>) -> Result<IdentityEvidence, SecurityError> {
            self.0.lock().unwrap().push("authentication");
            Ok(IdentityEvidence {
                user_id: "1".parse().unwrap(),
                tenant_id: Some("2".parse().unwrap()),
                internal: false,
            })
        }
        async fn validate_user(&self, _: SnowflakeId) -> Result<(), SecurityError> {
            self.0.lock().unwrap().push("user");
            Err(SecurityError::Forbidden)
        }
        async fn platform_access(&self, _: SnowflakeId) -> Result<(), SecurityError> {
            Err(SecurityError::Forbidden)
        }
        async fn membership(
            &self,
            _: SnowflakeId,
            _: SnowflakeId,
        ) -> Result<SnowflakeId, SecurityError> {
            self.0.lock().unwrap().push("tenant");
            Ok("2".parse().unwrap())
        }
        async fn authorize(&self, _: &Principal, _: &str) -> Result<(), SecurityError> {
            self.0.lock().unwrap().push("authorization");
            Ok(())
        }
    }

    let events = Arc::new(Mutex::new(Vec::new()));
    let handler_calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let calls = handler_calls.clone();
    let handler = move || {
        let calls = calls.clone();
        async move {
            calls.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            StatusCode::OK
        }
    };
    let router = protect(
        iam_http::PolicyRouter::new().route(
            "/tenant",
            policy_route(
                get(handler),
                Arc::new(Security::new(Backend(events.clone()))),
                RoutePolicy::Tenant,
                "read",
            ),
        ),
        HttpOptions::default(),
    )
    .unwrap();
    let response = router
        .oneshot(
            Request::builder()
                .uri("/tenant")
                .header("authorization", "Bearer token")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    assert_eq!(payload(response).await["code"], "TENANT.ACCESS_DENIED");
    assert_eq!(*events.lock().unwrap(), vec!["authentication", "user"]);
    assert_eq!(handler_calls.load(std::sync::atomic::Ordering::Relaxed), 0);
}

#[tokio::test]
async fn non_tenant_policies_ignore_malformed_tenant_header() {
    use iam_http::{IdentityEvidence, Principal, SecurityBackend, SecurityError, SnowflakeId};
    use std::sync::Mutex;

    #[derive(Clone)]
    struct Backend(Arc<Mutex<Vec<&'static str>>>);
    impl SecurityBackend for Backend {
        async fn authenticate(
            &self,
            bearer: Option<&str>,
        ) -> Result<IdentityEvidence, SecurityError> {
            self.0.lock().unwrap().push("authentication");
            if bearer != Some("token") {
                return Err(SecurityError::Unauthorized);
            }
            Ok(IdentityEvidence {
                user_id: "1".parse().unwrap(),
                tenant_id: None,
                internal: true,
            })
        }
        async fn validate_user(&self, _: SnowflakeId) -> Result<(), SecurityError> {
            self.0.lock().unwrap().push("user");
            Ok(())
        }
        async fn platform_access(&self, _: SnowflakeId) -> Result<(), SecurityError> {
            Ok(())
        }
        async fn membership(
            &self,
            _: SnowflakeId,
            _: SnowflakeId,
        ) -> Result<SnowflakeId, SecurityError> {
            self.0.lock().unwrap().push("tenant");
            Err(SecurityError::TenantDenied)
        }
        async fn authorize(&self, _: &Principal, _: &str) -> Result<(), SecurityError> {
            self.0.lock().unwrap().push("authorization");
            Ok(())
        }
    }

    let events = Arc::new(Mutex::new(Vec::new()));
    let security = Arc::new(Security::new(Backend(events.clone())));
    let handler = |Extension(context): Extension<RequestContext>| async move {
        if context
            .principal
            .as_ref()
            .is_some_and(|principal| principal.tenant().is_some())
        {
            StatusCode::INTERNAL_SERVER_ERROR
        } else {
            StatusCode::OK
        }
    };
    let router = protect(
        iam_http::PolicyRouter::new()
            .route(
                "/authenticated",
                policy_route(
                    get(handler),
                    security.clone(),
                    RoutePolicy::Authenticated,
                    "",
                ),
            )
            .route(
                "/platform",
                policy_route(
                    get(handler),
                    security.clone(),
                    RoutePolicy::Platform,
                    "platform.read",
                ),
            )
            .route(
                "/internal",
                policy_route(
                    get(handler),
                    security,
                    RoutePolicy::Internal,
                    "internal.read",
                ),
            ),
        HttpOptions::default(),
    )
    .unwrap();

    for path in ["/authenticated", "/platform", "/internal"] {
        events.lock().unwrap().clear();
        let response = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri(path)
                    .header("authorization", "Bearer token")
                    .header("x-tenant-id", "invalid")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            *events.lock().unwrap(),
            vec!["authentication", "user", "authorization"]
        );
    }
}

#[tokio::test]
async fn authorization_denial_precedes_handler_and_context_exposure() {
    use iam_http::{IdentityEvidence, Principal, SecurityBackend, SecurityError, SnowflakeId};
    use std::sync::{Mutex, atomic::AtomicUsize, atomic::Ordering};

    #[derive(Clone)]
    struct Backend(Arc<Mutex<Vec<&'static str>>>);
    impl SecurityBackend for Backend {
        async fn authenticate(&self, _: Option<&str>) -> Result<IdentityEvidence, SecurityError> {
            self.0.lock().unwrap().push("authentication");
            Ok(IdentityEvidence {
                user_id: "1".parse().unwrap(),
                tenant_id: Some("2".parse().unwrap()),
                internal: false,
            })
        }
        async fn validate_user(&self, _: SnowflakeId) -> Result<(), SecurityError> {
            self.0.lock().unwrap().push("user");
            Ok(())
        }
        async fn platform_access(&self, _: SnowflakeId) -> Result<(), SecurityError> {
            Err(SecurityError::Forbidden)
        }
        async fn membership(
            &self,
            _: SnowflakeId,
            _: SnowflakeId,
        ) -> Result<SnowflakeId, SecurityError> {
            self.0.lock().unwrap().push("tenant");
            Ok("2".parse().unwrap())
        }
        async fn authorize(&self, _: &Principal, _: &str) -> Result<(), SecurityError> {
            self.0.lock().unwrap().push("authorization");
            Err(SecurityError::Forbidden)
        }
    }

    let events = Arc::new(Mutex::new(Vec::new()));
    let handler_calls = Arc::new(AtomicUsize::new(0));
    let calls = handler_calls.clone();
    let handler = move |Extension(_): Extension<iam_http::TenantContext>| {
        let calls = calls.clone();
        async move {
            calls.fetch_add(1, Ordering::Relaxed);
            StatusCode::OK
        }
    };
    let router = protect(
        iam_http::PolicyRouter::new().route(
            "/tenant",
            policy_route(
                get(handler),
                Arc::new(Security::new(Backend(events.clone()))),
                RoutePolicy::Tenant,
                "read",
            ),
        ),
        HttpOptions::default(),
    )
    .unwrap();
    let response = router
        .oneshot(
            Request::builder()
                .uri("/tenant")
                .header("authorization", "Bearer token")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    assert_eq!(
        *events.lock().unwrap(),
        vec!["authentication", "user", "tenant", "authorization"]
    );
    assert_eq!(handler_calls.load(Ordering::Relaxed), 0);
}

#[tokio::test]
async fn malformed_tenant_header_is_ignored_on_tenant_route() {
    use iam_http::{
        IdentityEvidence, Principal, SecurityBackend, SecurityError, SnowflakeId, TenantContext,
    };

    struct Backend;
    impl SecurityBackend for Backend {
        async fn authenticate(&self, _: Option<&str>) -> Result<IdentityEvidence, SecurityError> {
            Ok(IdentityEvidence {
                user_id: "1".parse().unwrap(),
                tenant_id: Some("2".parse().unwrap()),
                internal: false,
            })
        }
        async fn validate_user(&self, _: SnowflakeId) -> Result<(), SecurityError> {
            Ok(())
        }
        async fn platform_access(&self, _: SnowflakeId) -> Result<(), SecurityError> {
            Err(SecurityError::Forbidden)
        }
        async fn membership(
            &self,
            _: SnowflakeId,
            _: SnowflakeId,
        ) -> Result<SnowflakeId, SecurityError> {
            Ok("5".parse().unwrap())
        }
        async fn authorize(&self, _: &Principal, _: &str) -> Result<(), SecurityError> {
            Ok(())
        }
    }

    let router = protect(
        iam_http::PolicyRouter::new().route(
            "/tenant",
            policy_route(
                get(|Extension(context): Extension<TenantContext>| async move {
                    Json(json!({"tenant": context.tenant_id()}))
                }),
                Arc::new(Security::new(Backend)),
                RoutePolicy::Tenant,
                "read",
            ),
        ),
        HttpOptions::default(),
    )
    .unwrap();
    let response = router
        .oneshot(
            Request::builder()
                .uri("/tenant")
                .header("authorization", "Bearer token")
                .header("x-tenant-id", "not-an-id")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(payload(response).await["tenant"], "2");
}

#[tokio::test]
async fn platform_policy_accepts_any_tenant_scope_and_never_constructs_tenant_context() {
    use iam_http::{IdentityEvidence, Principal, SecurityBackend, SecurityError, SnowflakeId};
    use std::sync::Mutex;

    #[derive(Clone)]
    struct Backend(Arc<Mutex<Vec<&'static str>>>);
    impl SecurityBackend for Backend {
        async fn authenticate(
            &self,
            bearer: Option<&str>,
        ) -> Result<IdentityEvidence, SecurityError> {
            self.0.lock().unwrap().push("authentication");
            let tenant_id = match bearer {
                Some("unscoped") => None,
                Some("scoped") => Some("9".parse().unwrap()),
                _ => return Err(SecurityError::Unauthorized),
            };
            Ok(IdentityEvidence {
                user_id: "1".parse().unwrap(),
                tenant_id,
                internal: false,
            })
        }
        async fn validate_user(&self, _: SnowflakeId) -> Result<(), SecurityError> {
            self.0.lock().unwrap().push("user");
            Ok(())
        }
        async fn platform_access(&self, _: SnowflakeId) -> Result<(), SecurityError> {
            self.0.lock().unwrap().push("platform_access");
            Ok(())
        }
        async fn membership(
            &self,
            _: SnowflakeId,
            _: SnowflakeId,
        ) -> Result<SnowflakeId, SecurityError> {
            self.0.lock().unwrap().push("membership");
            Err(SecurityError::TenantDenied)
        }
        async fn authorize(&self, _: &Principal, _: &str) -> Result<(), SecurityError> {
            self.0.lock().unwrap().push("authorization");
            Ok(())
        }
    }

    let events = Arc::new(Mutex::new(Vec::new()));
    let handler = |Extension(context): Extension<RequestContext>| async move {
        if context
            .principal
            .as_ref()
            .is_some_and(|principal| principal.tenant().is_some())
        {
            StatusCode::INTERNAL_SERVER_ERROR
        } else {
            StatusCode::OK
        }
    };
    let router = protect(
        iam_http::PolicyRouter::new().route(
            "/platform",
            policy_route(
                get(handler),
                Arc::new(Security::new(Backend(events.clone()))),
                RoutePolicy::Platform,
                "platform.read",
            ),
        ),
        HttpOptions::default(),
    )
    .unwrap();
    for token in ["unscoped", "scoped"] {
        events.lock().unwrap().clear();
        let response = router
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/platform")
                    .header("authorization", format!("Bearer {token}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            *events.lock().unwrap(),
            vec!["authentication", "user", "platform_access", "authorization"]
        );
    }
}
