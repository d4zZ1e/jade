use iam_database::{
    DbError, MIGRATOR, PgPoolOptions, migrate_down, migrate_up, migration_status, verify_schema,
};
use sqlx::{PgPool, Row};
use std::time::Duration;

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn migration_lifecycle(pool: PgPool) {
    assert_eq!(migration_status(&pool).await.unwrap().len(), 2);
    verify_schema(&pool).await.unwrap();
    let removed: Option<String> =
        sqlx::query_scalar("SELECT to_regclass('public.snowflake_workers')::text")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(removed.is_none());
    migrate_down(&pool, 1).await.unwrap();
    assert_eq!(verify_schema(&pool).await, Err(DbError::Migration));
    let restored: i64 = sqlx::query_scalar("SELECT count(*) FROM snowflake_workers")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(restored, 1024);
    migrate_up(&pool).await.unwrap();
    let (a, b) = tokio::join!(migrate_up(&pool), migrate_up(&pool));
    a.unwrap();
    b.unwrap();
    migrate_down(&pool, 2).await.unwrap();
    assert!(
        migration_status(&pool)
            .await
            .unwrap()
            .iter()
            .all(|(_, done)| !*done)
    );
    migrate_up(&pool).await.unwrap();
    sqlx::query("UPDATE _sqlx_migrations SET success=false")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(migrate_up(&pool).await, Err(DbError::Migration));
    assert_eq!(migration_status(&pool).await, Err(DbError::Migration));
    sqlx::query("UPDATE _sqlx_migrations SET success=true")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE _sqlx_migrations SET checksum = decode('00','hex')")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(migrate_up(&pool).await, Err(DbError::Migration));
    assert_eq!(migration_status(&pool).await, Err(DbError::Migration));
}
#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn identifier_roundtrip_without_worker_database_state(pool: PgPool) {
    let generator = iam_core::SnowflakeGenerator::new(1).unwrap();
    let id = generator.next_id().unwrap();
    let value: i64 = sqlx::query_scalar("SELECT $1::BIGINT")
        .bind(id.get())
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(value, id.get());
    // The generator has no pool or worker table and remains usable after the
    // database is disconnected. Readiness still checks the database separately.
    pool.close().await;
    assert!(generator.next_id().unwrap() > id);
}
#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn statement_timeout(pool: PgPool) {
    let mut conn = pool.acquire().await.unwrap();
    sqlx::query("SET statement_timeout='20ms'")
        .execute(&mut *conn)
        .await
        .unwrap();
    assert!(
        sqlx::query("SELECT pg_sleep(0.1)")
            .execute(&mut *conn)
            .await
            .is_err()
    );
    let row = sqlx::query("SELECT 1 as value")
        .fetch_one(&mut *conn)
        .await
        .unwrap();
    assert_eq!(row.get::<i32, _>("value"), 1);
    assert!(!MIGRATOR.iter().any(|m| m.description.contains("roles")));
}
#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn runtime_permissions_and_error_categories(pool: PgPool) {
    sqlx::query("DO $$ BEGIN IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname='iam_phase01_test_runtime') THEN CREATE ROLE iam_phase01_test_runtime NOSUPERUSER NOCREATEDB NOCREATEROLE NOBYPASSRLS; END IF; END $$").execute(&pool).await.unwrap();
    sqlx::raw_sql("REVOKE CREATE ON SCHEMA public FROM PUBLIC; GRANT USAGE ON SCHEMA public TO iam_phase01_test_runtime; GRANT SELECT,INSERT ON audit_events TO iam_phase01_test_runtime;").execute(&pool).await.unwrap();
    let mut connection = pool.acquire().await.unwrap();
    sqlx::query("SET ROLE iam_phase01_test_runtime")
        .execute(&mut *connection)
        .await
        .unwrap();
    for statement in [
        "CREATE TABLE denied(id BIGINT)",
        "ALTER TABLE audit_events ADD COLUMN denied INT",
        "DROP TABLE audit_events",
        "DELETE FROM audit_events",
        "UPDATE audit_events SET action='denied'",
    ] {
        assert!(
            sqlx::query(statement)
                .execute(&mut *connection)
                .await
                .is_err(),
            "permission check failed"
        );
    }
    sqlx::query("RESET ROLE")
        .execute(&mut *connection)
        .await
        .unwrap();
    let raw = sqlx::query("SELECT missing_column FROM audit_events")
        .execute(&pool)
        .await
        .unwrap_err();
    assert_eq!(DbError::from(raw), DbError::Internal);
    drop(connection);
    pool.close().await;
    assert_eq!(
        DbError::from(pool.acquire().await.unwrap_err()),
        DbError::Unavailable
    );
}
#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn pool_acquire_timeout_and_health(pool: PgPool) {
    let options = pool.connect_options().as_ref().clone();
    let bounded = iam_database::connect(
        options,
        PgPoolOptions::new()
            .max_connections(1)
            .min_connections(0)
            .acquire_timeout(Duration::from_secs(1))
            .idle_timeout(Duration::from_secs(1))
            .max_lifetime(Duration::from_secs(30)),
        20,
    )
    .await
    .unwrap();
    let connection = bounded.acquire().await.unwrap();
    assert_eq!(
        DbError::from(bounded.acquire().await.unwrap_err()),
        DbError::Unavailable
    );
    drop(connection);
    iam_database::health(&bounded).await.unwrap();
    assert!(
        sqlx::query("SELECT pg_sleep(0.1)")
            .execute(&bounded)
            .await
            .is_err()
    );
    iam_database::health(&bounded).await.unwrap();
    bounded.close().await;
}
#[sqlx::test(migrations = false)]
async fn startup_schema_check_does_not_create_metadata(pool: PgPool) {
    assert_eq!(verify_schema(&pool).await, Err(DbError::Migration));
    let metadata: Option<String> =
        sqlx::query_scalar("SELECT to_regclass('public._sqlx_migrations')::text")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(metadata.is_none());
}
#[sqlx::test(migrations = false)]
async fn invalid_sql_migration_rolls_back_partial_schema(pool: PgPool) {
    let migrator = sqlx::migrate::Migrator::new(std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/failing"
    )))
    .await
    .unwrap();
    let mut connection = pool.acquire().await.unwrap().detach();
    assert!(migrator.run(&mut connection).await.is_err());
    drop(connection);
    let exists: Option<String> =
        sqlx::query_scalar("SELECT to_regclass('public.must_rollback')::text")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(exists.is_none());
}
