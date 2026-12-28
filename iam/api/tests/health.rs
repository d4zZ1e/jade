use axum::{
    body::{Body, to_bytes},
    http::Request,
};
use iam_api::{AppState, Services, build_router};
use iam_core::SnowflakeGenerator;
use iam_database::PgPoolOptions;
use iam_http::HttpOptions;
use std::sync::Arc;
use tower::ServiceExt;
#[tokio::test]
async fn assembly_and_health_do_not_require_network() {
    let pool = PgPoolOptions::new()
        .connect_lazy("postgres://unused@127.0.0.1:1/offline")
        .unwrap();
    let ids = Arc::new(SnowflakeGenerator::new(12).unwrap());
    let services = Arc::new(Services::new(pool.clone(), ids.clone()));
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
        assert!(!r.headers().contains_key("x-request-id"));
        assert_eq!(r.headers()["x-content-type-options"], "nosniff");
        let bytes = to_bytes(r.into_body(), 65536).await.unwrap();
        assert!(!String::from_utf8_lossy(&bytes).contains("request_id"));
    }
    pool.close().await;
}
