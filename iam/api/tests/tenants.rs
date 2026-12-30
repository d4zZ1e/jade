mod common;

use axum::http::{Method, StatusCode, header};
use common::{
    PLATFORM_TOKEN, TENANT_TOKEN, TestResponse, platform_harness, request, tenant_harness,
};
use iam_api::{AuditActor, NewTenant, TenantChanges, TenantError, TenantFilter, TenantStatus};
use iam_database::PgPool;
use iam_http::PageRequest;
use iam_http::{RequestId, SnowflakeGenerator};
use serde_json::{Value, json};
use sqlx::Row;
use std::sync::Arc;

fn actor(ids: &SnowflakeGenerator) -> AuditActor {
    AuditActor {
        request_id: RequestId::now_v7(),
        actor_id: ids.next_id().unwrap(),
    }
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
    body
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn tenant_crud_list_conflicts_audit_and_lock_share_transaction(pool: PgPool) {
    let baseline_tenants = sqlx::query_scalar::<_, i64>("SELECT count(*) FROM tenants")
        .fetch_one(&pool)
        .await
        .unwrap() as u64;
    let ids = Arc::new(SnowflakeGenerator::new(21).unwrap());
    let services = common::services(pool.clone(), ids.clone());
    let tenants = services.tenant.clone();

    let acme = tenants
        .create(
            NewTenant {
                code: "  Acme.Prod-01  ".into(),
                name: "  Acme Production  ".into(),
            },
            actor(&ids),
        )
        .await
        .unwrap();
    assert_eq!(acme.code, "acme.prod-01");
    assert_eq!(acme.name, "Acme Production");
    assert_eq!(acme.status, TenantStatus::Active);
    assert!(acme.id.get() > 0);

    let audit_text: String = sqlx::query_scalar(
        "SELECT coalesce(before_data::text,'') || ' ' || coalesce(after_data::text,'') \
         FROM audit_events WHERE resource_id=$1 AND action='tenant.create' AND result='success'",
    )
    .bind(acme.id.get())
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(audit_text.contains("active"));
    assert!(!audit_text.contains("acme.prod-01"));
    assert!(!audit_text.contains("Acme Production"));

    assert_eq!(tenants.get(acme.id).await.unwrap(), acme);
    assert!(matches!(
        tenants.get(ids.next_id().unwrap()).await,
        Err(TenantError::NotFound)
    ));
    assert!(matches!(
        tenants
            .create(
                NewTenant {
                    code: " ACME.PROD-01 ".into(),
                    name: "Duplicate".into(),
                },
                actor(&ids),
            )
            .await,
        Err(TenantError::CodeConflict)
    ));
    assert!(matches!(
        tenants
            .create(
                NewTenant {
                    code: "invalid code".into(),
                    name: "Invalid".into(),
                },
                actor(&ids),
            )
            .await,
        Err(TenantError::Validation(_))
    ));

    let beta = tenants
        .create(
            NewTenant {
                code: "beta".into(),
                name: "Beta".into(),
            },
            actor(&ids),
        )
        .await
        .unwrap();
    let gamma = tenants
        .create(
            NewTenant {
                code: "gamma".into(),
                name: "Gamma".into(),
            },
            actor(&ids),
        )
        .await
        .unwrap();

    let disabled = tenants
        .update(
            acme.id,
            TenantChanges {
                name: Some("  Acme Updated  ".into()),
                status: Some(TenantStatus::Disabled),
            },
            actor(&ids),
        )
        .await
        .unwrap();
    assert_eq!(disabled.code, "acme.prod-01");
    assert_eq!(disabled.name, "Acme Updated");
    assert_eq!(disabled.status, TenantStatus::Disabled);
    assert_eq!(disabled.created_at, acme.created_at);
    assert_eq!(
        tenants
            .list(
                TenantFilter {
                    status: Some(TenantStatus::Disabled),
                },
                PageRequest::default(),
            )
            .await
            .unwrap()
            .0,
        vec![disabled.clone()]
    );
    let active = tenants
        .list(TenantFilter::default(), PageRequest::default())
        .await
        .unwrap();
    assert_eq!(active.0.len() as u64, baseline_tenants + 3);
    assert_eq!(active.1.total, baseline_tenants + 3);

    let reenabled = tenants
        .update(
            acme.id,
            TenantChanges {
                name: None,
                status: Some(TenantStatus::Active),
            },
            actor(&ids),
        )
        .await
        .unwrap();
    assert_eq!(reenabled.status, TenantStatus::Active);
    assert_eq!(reenabled.name, "Acme Updated");

    sqlx::query(
        "UPDATE tenants SET created_at='2026-01-01T00:00:00Z' \
         WHERE id = ANY($1)",
    )
    .bind(vec![acme.id.get(), beta.id.get(), gamma.id.get()])
    .execute(&pool)
    .await
    .unwrap();
    let first_page = tenants
        .list(
            TenantFilter::default(),
            PageRequest {
                page: 1,
                page_size: 2,
                sort: Some("created_at".into()),
            },
        )
        .await
        .unwrap();
    assert_eq!(
        first_page
            .0
            .iter()
            .map(|tenant| tenant.id)
            .collect::<Vec<_>>(),
        vec![acme.id, beta.id]
    );
    assert_eq!(first_page.1.total, baseline_tenants + 3);
    assert_eq!(first_page.1.total_pages, 2);
    assert!(first_page.1.has_next);
    let second_page = tenants
        .list(
            TenantFilter::default(),
            PageRequest {
                page: 2,
                page_size: 2,
                sort: Some("created_at".into()),
            },
        )
        .await
        .unwrap();
    assert_eq!(second_page.0.len() as u64, baseline_tenants + 1);
    assert_eq!(second_page.0[0].id, gamma.id);
    assert!(!second_page.1.has_next);

    for page in [
        PageRequest {
            page: 0,
            ..Default::default()
        },
        PageRequest {
            page_size: 101,
            ..Default::default()
        },
        PageRequest {
            sort: Some("id;DROP TABLE tenants".into()),
            ..Default::default()
        },
    ] {
        assert!(matches!(
            tenants.list(TenantFilter::default(), page).await,
            Err(TenantError::Validation(_))
        ));
    }

    let mut tx = pool.begin().await.unwrap();
    let locked: Option<i64> = sqlx::query_scalar("SELECT id FROM tenants WHERE id=$1 FOR UPDATE")
        .bind(acme.id.get())
        .fetch_optional(&mut *tx)
        .await
        .unwrap();
    assert_eq!(locked, Some(acme.id.get()));
    sqlx::query("UPDATE tenants SET name='temporary' WHERE id=$1")
        .bind(acme.id.get())
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.rollback().await.unwrap();
    assert_eq!(tenants.get(acme.id).await.unwrap().name, "Acme Updated");
    let mut tx = pool.begin().await.unwrap();
    let missing: Option<i64> = sqlx::query_scalar("SELECT id FROM tenants WHERE id=$1 FOR UPDATE")
        .bind(ids.next_id().unwrap().get())
        .fetch_optional(&mut *tx)
        .await
        .unwrap();
    assert!(missing.is_none());
    tx.rollback().await.unwrap();

    let payloads: String = sqlx::query_scalar(
        "SELECT coalesce(string_agg(coalesce(before_data::text,'') || \
         coalesce(after_data::text,''),' '),'') FROM audit_events",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(!payloads.contains("acme.prod-01"));
    assert!(!payloads.contains("Acme Updated"));
    assert!(!payloads.contains("Beta"));
    assert!(!payloads.contains("Gamma"));
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn audit_failure_rolls_back_tenant_writes_and_persists_failed_audit(pool: PgPool) {
    let ids = Arc::new(SnowflakeGenerator::new(22).unwrap());
    let services = common::services(pool.clone(), ids.clone());
    let tenants = services.tenant.clone();
    let baseline = tenants
        .create(
            NewTenant {
                code: "baseline".into(),
                name: "Baseline".into(),
            },
            actor(&ids),
        )
        .await
        .unwrap();
    sqlx::raw_sql(
        r#"
        CREATE FUNCTION fail_tenant_success_audit() RETURNS trigger LANGUAGE plpgsql AS $$
        BEGIN
            IF NEW.result = 'success' AND NEW.resource_type = 'tenant' THEN
                RAISE EXCEPTION 'injected audit failure';
            END IF;
            RETURN NEW;
        END;
        $$;
        CREATE TRIGGER fail_tenant_success_audit_trigger
            BEFORE INSERT ON audit_events
            FOR EACH ROW EXECUTE FUNCTION fail_tenant_success_audit();
        "#,
    )
    .execute(&pool)
    .await
    .unwrap();

    assert!(matches!(
        tenants
            .create(
                NewTenant {
                    code: "blocked".into(),
                    name: "Blocked".into(),
                },
                actor(&ids),
            )
            .await,
        Err(TenantError::Internal)
    ));
    let created: i64 = sqlx::query_scalar("SELECT count(*) FROM tenants WHERE code='blocked'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(created, 0);

    assert!(matches!(
        tenants
            .update(
                baseline.id,
                TenantChanges {
                    name: Some("Changed".into()),
                    ..Default::default()
                },
                actor(&ids),
            )
            .await,
        Err(TenantError::Internal)
    ));
    assert_eq!(tenants.get(baseline.id).await.unwrap().name, "Baseline");

    let failure_events = sqlx::query(
        "SELECT action, failure_reason, resource_id, before_data, after_data \
             FROM audit_events WHERE result='failure' ORDER BY created_at, id",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(failure_events.len(), 2);
    assert_eq!(
        failure_events[0].get::<String, _>("action"),
        "tenant.create"
    );
    assert_eq!(
        failure_events[0].get::<Option<String>, _>("failure_reason"),
        Some("internal".to_owned())
    );
    assert_eq!(
        failure_events[0]
            .get::<Option<Value>, _>("after_data")
            .unwrap()["status"],
        "active"
    );
    assert_eq!(
        failure_events[1].get::<String, _>("action"),
        "tenant.update"
    );
    assert_eq!(
        failure_events[1].get::<Option<String>, _>("failure_reason"),
        Some("internal".to_owned())
    );
    assert_eq!(
        failure_events[1].get::<Option<i64>, _>("resource_id"),
        Some(baseline.id.get())
    );
    assert_eq!(
        failure_events[1]
            .get::<Option<Value>, _>("before_data")
            .unwrap()["status"],
        "active"
    );
    assert_eq!(
        failure_events[1]
            .get::<Option<Value>, _>("after_data")
            .unwrap()["status"],
        "active"
    );
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn tenant_http_contract_preserves_state_and_enforces_platform_access(pool: PgPool) {
    let ids = common::ids();
    let harness = platform_harness(
        pool.clone(),
        ids.clone(),
        &[
            "platform:tenant:read",
            "platform:tenant:create",
            "platform:tenant:update",
        ],
    );

    let unauthenticated = request(
        &harness.router,
        Method::GET,
        "/api/v1/tenants",
        None,
        None,
        &[],
    )
    .await;
    assert_error(
        &unauthenticated,
        StatusCode::UNAUTHORIZED,
        "AUTH.AUTHENTICATION_REQUIRED",
    );
    let create = request(
        &harness.router,
        Method::POST,
        "/api/v1/tenants",
        Some(PLATFORM_TOKEN),
        Some(json!({
            "code": "  Acme.Prod-01  ",
            "name": "  Acme Production  "
        })),
        &[],
    )
    .await;
    assert_eq!(create.status, StatusCode::OK);
    let created = create.json();
    let tenant_id = created["data"]["id"].as_str().unwrap().to_owned();
    assert_eq!(
        create.headers.get(header::LOCATION).unwrap(),
        format!("/api/v1/tenants/{tenant_id}").as_str()
    );
    assert_eq!(created["data"]["code"], "acme.prod-01");
    assert_eq!(created["data"]["name"], "Acme Production");
    assert_eq!(created["data"]["status"], "active");
    assert_eq!(created["data"].as_object().unwrap().len(), 6);
    assert_eq!(
        create
            .headers
            .get("x-request-id")
            .unwrap()
            .to_str()
            .unwrap(),
        created["request_id"].as_str().unwrap()
    );

    let duplicate = request(
        &harness.router,
        Method::POST,
        "/api/v1/tenants",
        Some(PLATFORM_TOKEN),
        Some(json!({
            "code": " ACME.PROD-01 ",
            "name": "Duplicate"
        })),
        &[],
    )
    .await;
    assert_error(&duplicate, StatusCode::CONFLICT, "TENANT.CODE_CONFLICT");
    let duplicate_count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM tenants WHERE code='acme.prod-01'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(duplicate_count, 1);

    let invalid = request(
        &harness.router,
        Method::POST,
        "/api/v1/tenants",
        Some(PLATFORM_TOKEN),
        Some(json!({"code": "bad code", "name": "Valid"})),
        &[],
    )
    .await;
    let invalid_body = assert_error(
        &invalid,
        StatusCode::UNPROCESSABLE_ENTITY,
        "TENANT.VALIDATION_FAILED",
    );
    assert!(invalid_body.get("errors").is_none());
    let unknown = request(
        &harness.router,
        Method::POST,
        "/api/v1/tenants",
        Some(PLATFORM_TOKEN),
        Some(json!({"code": "valid.code", "name": "Valid", "status": "disabled"})),
        &[],
    )
    .await;
    assert_error(&unknown, StatusCode::BAD_REQUEST, "COMMON.BAD_REQUEST");

    let detail = request(
        &harness.router,
        Method::GET,
        &format!("/api/v1/tenants/{tenant_id}"),
        Some(PLATFORM_TOKEN),
        None,
        &[],
    )
    .await;
    assert_eq!(detail.status, StatusCode::OK);
    assert_eq!(detail.json()["data"]["id"], tenant_id);
    let missing = request(
        &harness.router,
        Method::GET,
        "/api/v1/tenants/9007199254740993",
        Some(PLATFORM_TOKEN),
        None,
        &[],
    )
    .await;
    assert_error(&missing, StatusCode::NOT_FOUND, "TENANT.NOT_FOUND");
    let missing_update = request(
        &harness.router,
        Method::PATCH,
        "/api/v1/tenants/9007199254740993",
        Some(PLATFORM_TOKEN),
        Some(json!({"status": "disabled"})),
        &[],
    )
    .await;
    assert_error(&missing_update, StatusCode::NOT_FOUND, "TENANT.NOT_FOUND");

    let immutable = request(
        &harness.router,
        Method::PATCH,
        &format!("/api/v1/tenants/{tenant_id}"),
        Some(PLATFORM_TOKEN),
        Some(json!({"code": "changed.code"})),
        &[],
    )
    .await;
    assert_error(&immutable, StatusCode::BAD_REQUEST, "COMMON.BAD_REQUEST");
    let null_name = request(
        &harness.router,
        Method::PATCH,
        &format!("/api/v1/tenants/{tenant_id}"),
        Some(PLATFORM_TOKEN),
        Some(json!({"name": null})),
        &[],
    )
    .await;
    let null_name_body = assert_error(
        &null_name,
        StatusCode::UNPROCESSABLE_ENTITY,
        "TENANT.VALIDATION_FAILED",
    );
    assert!(null_name_body.get("errors").is_none());
    let disabled = request(
        &harness.router,
        Method::PATCH,
        &format!("/api/v1/tenants/{tenant_id}"),
        Some(PLATFORM_TOKEN),
        Some(json!({"name": "Updated Acme", "status": "disabled"})),
        &[],
    )
    .await;
    assert_eq!(disabled.status, StatusCode::OK);
    assert_eq!(disabled.json()["data"]["status"], "disabled");
    assert_eq!(disabled.json()["data"]["name"], "Updated Acme");
    let active = request(
        &harness.router,
        Method::PATCH,
        &format!("/api/v1/tenants/{tenant_id}"),
        Some(PLATFORM_TOKEN),
        Some(json!({"status": "active"})),
        &[],
    )
    .await;
    assert_eq!(active.status, StatusCode::OK);
    assert_eq!(active.json()["data"]["status"], "active");

    let listed = request(
        &harness.router,
        Method::GET,
        "/api/v1/tenants?status=active&sort=-created_at&page=1&page_size=1",
        Some(PLATFORM_TOKEN),
        None,
        &[],
    )
    .await;
    assert_eq!(listed.status, StatusCode::OK);
    let listed_body = listed.json();
    assert_eq!(listed_body["data"].as_array().unwrap().len(), 1);
    assert_eq!(listed_body["pagination"]["total"], 2);
    assert_eq!(listed_body["pagination"]["total_pages"], 2);
    assert_eq!(listed_body["pagination"]["has_next"], true);

    for (uri, expected_status, expected_code) in [
        (
            "/api/v1/tenants?page=0",
            StatusCode::UNPROCESSABLE_ENTITY,
            "TENANT.VALIDATION_FAILED",
        ),
        (
            "/api/v1/tenants?sort=code;DROP",
            StatusCode::UNPROCESSABLE_ENTITY,
            "TENANT.VALIDATION_FAILED",
        ),
        (
            "/api/v1/tenants?status=removed",
            StatusCode::UNPROCESSABLE_ENTITY,
            "TENANT.VALIDATION_FAILED",
        ),
        (
            "/api/v1/tenants?tenant_id=1",
            StatusCode::BAD_REQUEST,
            "COMMON.BAD_REQUEST",
        ),
    ] {
        let response = request(
            &harness.router,
            Method::GET,
            uri,
            Some(PLATFORM_TOKEN),
            None,
            &[],
        )
        .await;
        assert_error(&response, expected_status, expected_code);
    }

    let delete = request(
        &harness.router,
        Method::DELETE,
        &format!("/api/v1/tenants/{tenant_id}"),
        Some(PLATFORM_TOKEN),
        None,
        &[],
    )
    .await;
    assert_eq!(delete.status, StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(
        request(
            &harness.router,
            Method::GET,
            &format!("/api/v1/tenants/{tenant_id}"),
            Some(PLATFORM_TOKEN),
            None,
            &[],
        )
        .await
        .status,
        StatusCode::OK
    );

    let audit_before: i64 = sqlx::query_scalar("SELECT count(*) FROM audit_events")
        .fetch_one(&pool)
        .await
        .unwrap();
    let read_only = platform_harness(pool.clone(), ids.clone(), &["platform:tenant:read"]);
    let denied_create = request(
        &read_only.router,
        Method::POST,
        "/api/v1/tenants",
        Some(PLATFORM_TOKEN),
        Some(json!({"code": "denied", "name": "Denied"})),
        &[],
    )
    .await;
    assert_error(
        &denied_create,
        StatusCode::FORBIDDEN,
        "AUTH.PERMISSION_DENIED",
    );
    let denied_count: i64 = sqlx::query_scalar("SELECT count(*) FROM tenants WHERE code='denied'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(denied_count, 0);
    let audit_after: i64 = sqlx::query_scalar("SELECT count(*) FROM audit_events")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(audit_after, audit_before);

    let tenant_scoped = tenant_harness(
        pool,
        ids,
        &[
            "platform:tenant:read",
            "platform:tenant:create",
            "platform:tenant:update",
        ],
    );
    let denied_scope = request(
        &tenant_scoped.router,
        Method::GET,
        "/api/v1/tenants",
        Some(TENANT_TOKEN),
        None,
        &[],
    )
    .await;
    assert_error(
        &denied_scope,
        StatusCode::FORBIDDEN,
        "AUTH.PERMISSION_DENIED",
    );
}
