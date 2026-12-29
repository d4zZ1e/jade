use iam_api::{ActorType, AuditEvent, AuditResult, AuditService, FailureReason};
use iam_database::PgPool;
use iam_http::{RequestId, SnowflakeGenerator};
use serde_json::{Value, json};
fn event(g: &SnowflakeGenerator) -> AuditEvent {
    AuditEvent {
        id: g.next_id().unwrap(),
        request_id: RequestId::now_v7(),
        tenant_id: None,
        actor_type: ActorType::System,
        actor_id: None,
        action: "fixture.update".into(),
        resource_type: "fixture".into(),
        resource_id: Some(g.next_id().unwrap()),
        before_data: Some(
            json!({"name":"before","password":"SECRET_SENTINEL","status":{"token":"SECRET_SENTINEL"}}),
        ),
        after_data: Some(json!({"name":"after","authorization":"SECRET_SENTINEL"})),
        result: AuditResult::Success,
        failure_reason: None,
        created_at: chrono::Utc::now(),
    }
}
#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn audit_commit_rollback_and_failure(pool: PgPool) {
    let g = SnowflakeGenerator::new(17).unwrap();
    let audit = AuditService::new(pool.clone());
    sqlx::query("CREATE TABLE fixture_operations (id BIGINT PRIMARY KEY CHECK(id>0))")
        .execute(&pool)
        .await
        .unwrap();
    let mut e = event(&g);
    let mut tx = pool.begin().await.unwrap();
    sqlx::query("INSERT INTO fixture_operations VALUES($1)")
        .bind(e.resource_id.unwrap().get())
        .execute(&mut *tx)
        .await
        .unwrap();
    audit.record_success(&mut tx, &e).await.unwrap();
    tx.commit().await.unwrap();
    let stored_request_id: String =
        sqlx::query_scalar("SELECT request_id::text FROM audit_events WHERE id=$1")
            .bind(e.id.get())
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(stored_request_id, e.request_id.to_string());
    assert_eq!(e.request_id.as_uuid().get_version_num(), 7);
    let data: Value = sqlx::query_scalar("SELECT before_data FROM audit_events WHERE id=$1")
        .bind(e.id.get())
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(data, json!({"name":"before"}));
    assert!(!data.to_string().contains("SECRET_SENTINEL"));
    let at: chrono::DateTime<chrono::Utc> =
        sqlx::query_scalar("SELECT created_at FROM audit_events WHERE id=$1")
            .bind(e.id.get())
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(at.timestamp_millis(), e.created_at.timestamp_millis());
    e.id = g.next_id().unwrap();
    e.resource_id = Some(g.next_id().unwrap());
    let mut tx = pool.begin().await.unwrap();
    sqlx::query("INSERT INTO fixture_operations VALUES($1)")
        .bind(e.resource_id.unwrap().get())
        .execute(&mut *tx)
        .await
        .unwrap();
    audit.record_success(&mut tx, &e).await.unwrap();
    tx.rollback().await.unwrap();
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM audit_events WHERE id=$1")
        .bind(e.id.get())
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
    e.result = AuditResult::Failure;
    e.failure_reason = Some(FailureReason::Conflict);
    audit.record_failure(&e).await.unwrap();
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM fixture_operations WHERE id=$1")
        .bind(e.resource_id.unwrap().get())
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
    // A duplicate audit ID aborts the critical operation in the same transaction.
    e.result = AuditResult::Success;
    e.failure_reason = None;
    let mut tx = pool.begin().await.unwrap();
    sqlx::query("INSERT INTO fixture_operations VALUES($1)")
        .bind(e.resource_id.unwrap().get())
        .execute(&mut *tx)
        .await
        .unwrap();
    assert!(audit.record_success(&mut tx, &e).await.is_err());
    tx.rollback().await.unwrap();
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM fixture_operations WHERE id=$1")
        .bind(e.resource_id.unwrap().get())
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
    // Tenant events require tenant and actor; no unauthenticated context is minted.
    let mut tenant = event(&g);
    tenant.actor_type = ActorType::Tenant;
    assert!(!tenant.valid());
    tenant.tenant_id = Some(g.next_id().unwrap());
    tenant.actor_id = Some(g.next_id().unwrap());
    assert!(tenant.valid());
    let mut tx = pool.begin().await.unwrap();
    audit.record_success(&mut tx, &tenant).await.unwrap();
    tx.commit().await.unwrap();
    pool.close().await;
    let mut failure = event(&g);
    failure.result = AuditResult::Failure;
    failure.failure_reason = Some(FailureReason::Internal);
    assert!(audit.record_failure(&failure).await.is_err());
}
