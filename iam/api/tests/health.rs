mod common;

use axum::{
    body::{Body, to_bytes},
    http::Request,
};
use iam_api::{AppState, build_router};
use iam_database::PgPoolOptions;
use iam_http::HttpOptions;
use iam_http::SnowflakeGenerator;
use std::sync::Arc;
use tower::ServiceExt;
#[tokio::test]
async fn assembly_and_health_do_not_require_network() {
    let pool = PgPoolOptions::new()
        .connect_lazy("postgres://unused@127.0.0.1:1/offline")
        .unwrap();
    let ids = Arc::new(SnowflakeGenerator::new(12).unwrap());
    let services = common::services(pool.clone(), ids.clone());
    let app = build_router(
        AppState {
            services: services.clone(),
        },
        HttpOptions::default(),
    )
    .unwrap();
    assert!(!services.is_ready());
    services.set_ready(true);
    assert!(services.is_ready());
    ids.invalidate();
    assert!(!services.is_ready());
    for (path, status) in [("/health/live", 200), ("/health/ready", 503)] {
        let r = app
            .clone()
            .oneshot(Request::builder().uri(path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(r.status().as_u16(), status);
        let request_id = r.headers()["x-request-id"].to_str().unwrap().to_owned();
        assert_eq!(
            request_id
                .parse::<iam_http::RequestId>()
                .unwrap()
                .as_uuid()
                .get_version_num(),
            7
        );
        assert_eq!(r.headers()["x-content-type-options"], "nosniff");
        let bytes = to_bytes(r.into_body(), 65536).await.unwrap();
        let body: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(body["request_id"], request_id);
        assert_eq!(body.as_object().unwrap().len(), 4);
        if status == 200 {
            assert_eq!(body["code"], 200);
            assert_eq!(body["message"], "success");
        } else {
            assert_eq!(body["code"], "COMMON.UNAVAILABLE");
            assert!(body["data"].is_null());
        }
    }
    pool.close().await;
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn ready_success_and_concurrent_live_requests_use_independent_ids(
    pool: iam_database::PgPool,
) {
    let services = common::services(pool, common::ids());
    services.set_ready(true);
    let app = build_router(AppState { services }, HttpOptions::default()).unwrap();
    let ready = common::request(
        &app,
        axum::http::Method::GET,
        "/health/ready",
        None,
        None,
        &[],
    )
    .await;
    common::assert_success(&ready, false);
    assert_eq!(ready.json()["data"]["status"], "ready");
    let mut requests = tokio::task::JoinSet::new();
    for _ in 0..16 {
        let app = app.clone();
        requests.spawn(async move {
            let response = common::request(
                &app,
                axum::http::Method::GET,
                "/health/live",
                None,
                None,
                &[("x-request-id", "forged")],
            )
            .await;
            common::assert_success(&response, false);
            response.json()["request_id"].as_str().unwrap().to_owned()
        });
    }
    let mut ids = std::collections::HashSet::new();
    while let Some(result) = requests.join_next().await {
        assert!(ids.insert(result.unwrap()));
    }
}
