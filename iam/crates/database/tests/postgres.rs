use iam_database::{
    DbError, MIGRATOR, PgPoolOptions, migrate_down, migrate_up, migration_status, verify_schema,
};
use sqlx::{PgPool, Row};
use std::time::Duration;

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn migration_lifecycle(pool: PgPool) {
    assert_eq!(migration_status(&pool).await.unwrap().len(), 5);
    verify_schema(&pool).await.unwrap();
    let removed: Option<String> =
        sqlx::query_scalar("SELECT to_regclass('public.snowflake_workers')::text")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(removed.is_none());
    let users: Option<String> = sqlx::query_scalar("SELECT to_regclass('public.users')::text")
        .fetch_one(&pool)
        .await
        .unwrap();
    let credentials: Option<String> =
        sqlx::query_scalar("SELECT to_regclass('public.user_credentials')::text")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(users.is_some());
    assert!(credentials.is_some());
    let tenants: Option<String> = sqlx::query_scalar("SELECT to_regclass('public.tenants')::text")
        .fetch_one(&pool)
        .await
        .unwrap();
    let members: Option<String> =
        sqlx::query_scalar("SELECT to_regclass('public.tenant_members')::text")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(tenants.is_some());
    assert!(members.is_some());
    assert_eq!(audit_request_id_type(&pool).await, "uuid");
    migrate_down(&pool, 1).await.unwrap();
    let tenants: Option<String> = sqlx::query_scalar("SELECT to_regclass('public.tenants')::text")
        .fetch_one(&pool)
        .await
        .unwrap();
    let members: Option<String> =
        sqlx::query_scalar("SELECT to_regclass('public.tenant_members')::text")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(tenants.is_none());
    assert!(members.is_none());
    assert_eq!(audit_request_id_type(&pool).await, "uuid");
    assert_eq!(verify_schema(&pool).await, Err(DbError::Migration));
    migrate_down(&pool, 1).await.unwrap();
    assert_eq!(verify_schema(&pool).await, Err(DbError::Migration));
    assert_eq!(audit_request_id_type(&pool).await, "bigint");
    let users: Option<String> = sqlx::query_scalar("SELECT to_regclass('public.users')::text")
        .fetch_one(&pool)
        .await
        .unwrap();
    let credentials: Option<String> =
        sqlx::query_scalar("SELECT to_regclass('public.user_credentials')::text")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(users.is_some());
    assert!(credentials.is_some());
    migrate_down(&pool, 1).await.unwrap();
    let users: Option<String> = sqlx::query_scalar("SELECT to_regclass('public.users')::text")
        .fetch_one(&pool)
        .await
        .unwrap();
    let credentials: Option<String> =
        sqlx::query_scalar("SELECT to_regclass('public.user_credentials')::text")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(users.is_none());
    assert!(credentials.is_none());
    migrate_down(&pool, 1).await.unwrap();
    let restored: i64 = sqlx::query_scalar("SELECT count(*) FROM snowflake_workers")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(restored, 1024);
    migrate_up(&pool).await.unwrap();
    let (a, b) = tokio::join!(migrate_up(&pool), migrate_up(&pool));
    a.unwrap();
    b.unwrap();
    migrate_down(&pool, 5).await.unwrap();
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

async fn audit_request_id_type(pool: &PgPool) -> String {
    sqlx::query_scalar(
        "SELECT data_type FROM information_schema.columns \
         WHERE table_schema='public' AND table_name='audit_events' AND column_name='request_id'",
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

#[sqlx::test(migrations = false)]
async fn audit_request_id_uuid_migration_keeps_legacy_grouping(pool: PgPool) {
    for sql in [
        include_str!("../../../migrations/202612280001_foundation.up.sql"),
        include_str!("../../../migrations/202612280002_remove_worker_coordination.up.sql"),
        include_str!("../../../migrations/202612280003_user_credentials.up.sql"),
    ] {
        sqlx::raw_sql(sql).execute(&pool).await.unwrap();
    }
    sqlx::query(
        "INSERT INTO audit_events (id, request_id, actor_type, action, resource_type, result) VALUES \
         (1, 9007199254740993, 'system', 'user.create', 'user', 'success'), \
         (2, 9007199254740993, 'system', 'user.update', 'user', 'success'), \
         (3, 9007199254740994, 'system', 'user.lock', 'user', 'success')",
    )
    .execute(&pool)
    .await
    .unwrap();

    sqlx::raw_sql(include_str!(
        "../../../migrations/202612280004_request_id_uuid.up.sql"
    ))
    .execute(&pool)
    .await
    .unwrap();

    assert_eq!(audit_request_id_type(&pool).await, "uuid");
    let nullable: String = sqlx::query_scalar(
        "SELECT is_nullable FROM information_schema.columns \
         WHERE table_schema='public' AND table_name='audit_events' AND column_name='request_id'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(nullable, "NO");
    let rows: Vec<(i64, String)> =
        sqlx::query_as("SELECT id, request_id::text FROM audit_events ORDER BY id")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0].1, rows[1].1);
    assert_ne!(rows[0].1, rows[2].1);
    for (_, request_id) in &rows {
        let bytes = request_id.as_bytes();
        assert_eq!(bytes.len(), 36);
        assert_eq!(bytes[8], b'-');
        assert_eq!(bytes[13], b'-');
        assert_eq!(bytes[14], b'5');
        assert_eq!(bytes[18], b'-');
        assert!(b"89ab".contains(&bytes[19]));
        assert_eq!(bytes[23], b'-');
    }
    sqlx::query(
        "INSERT INTO audit_events (id, request_id, actor_type, action, resource_type, result) \
         VALUES (4, '0190f5b2-3c4d-7e5f-8a6b-7c8d9e0f1a2b'::uuid, 'system', 'user.create', 'user', 'success')",
    )
    .execute(&pool)
    .await
    .unwrap();
    for invalid in [
        "INSERT INTO audit_events (id, request_id, actor_type, action, resource_type, result) VALUES (5, 'not-a-uuid'::uuid, 'system', 'user.create', 'user', 'success')",
        "INSERT INTO audit_events (id, request_id, actor_type, action, resource_type, result) VALUES (6, NULL, 'system', 'user.create', 'user', 'success')",
    ] {
        assert!(sqlx::query(invalid).execute(&pool).await.is_err());
    }

    sqlx::raw_sql(include_str!(
        "../../../migrations/202612280004_request_id_uuid.down.sql"
    ))
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(audit_request_id_type(&pool).await, "bigint");
    let positive: Option<bool> =
        sqlx::query_scalar("SELECT bool_and(request_id > 0) FROM audit_events")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(positive, Some(true));
}

fn constraint_name(error: sqlx::Error) -> Option<String> {
    match error {
        sqlx::Error::Database(database) => database.constraint().map(str::to_owned),
        _ => None,
    }
}

fn fixture_hash() -> String {
    ["$", "argon2id$", "fixture"].concat()
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn user_credentials_constraints(pool: PgPool) {
    let user_id = 9007199254740993_i64;
    let credential_id = user_id + 1_000;
    let hash = fixture_hash();

    for id in [0_i64, -1_i64] {
        assert_eq!(
            constraint_name(
                sqlx::query(
                    "INSERT INTO users(id,username,email,status) VALUES($1,'validname','valid@example.com','active')",
                )
                .bind(id)
                .execute(&pool)
                .await
                .unwrap_err(),
            )
            .as_deref(),
            Some("users_id_positive")
        );
    }
    sqlx::query(
        "INSERT INTO users(id,username,email,status) VALUES($1,'validname','valid@example.com','active')",
    )
    .bind(user_id)
    .execute(&pool)
    .await
    .unwrap();

    assert_eq!(
        constraint_name(
            sqlx::query(
                "INSERT INTO users(id,username,email,status) VALUES($1,'validname','other@example.com','active')",
            )
            .bind(user_id + 10)
            .execute(&pool)
            .await
            .unwrap_err(),
        )
        .as_deref(),
        Some("users_username_key")
    );
    assert_eq!(
        constraint_name(
            sqlx::query(
                "INSERT INTO users(id,username,email,status) VALUES($1,'othername','valid@example.com','active')",
            )
            .bind(user_id + 11)
            .execute(&pool)
            .await
            .unwrap_err(),
        )
        .as_deref(),
        Some("users_email_key")
    );
    assert_eq!(
        constraint_name(
            sqlx::query(
                "INSERT INTO users(id,username,email,status) VALUES($1,' Mixed ','mixed@example.com','active')",
            )
            .bind(user_id + 12)
            .execute(&pool)
            .await
            .unwrap_err(),
        )
        .as_deref(),
        Some("users_username_format")
    );
    assert_eq!(
        constraint_name(
            sqlx::query(
                "INSERT INTO users(id,username,email,status) VALUES($1,'mixedname',' MIXED@Example.COM ','active')",
            )
            .bind(user_id + 13)
            .execute(&pool)
            .await
            .unwrap_err(),
        )
        .as_deref(),
        Some("users_email_format")
    );

    assert_eq!(
        constraint_name(
            sqlx::query(
                "INSERT INTO user_credentials(id,user_id,credential_type,credential_hash) VALUES($1,$2,'unknown',$3)",
            )
            .bind(credential_id)
            .bind(user_id)
            .bind(&hash)
            .execute(&pool)
            .await
            .unwrap_err(),
        )
        .as_deref(),
        Some("user_credentials_type_valid")
    );
    sqlx::query(
        "INSERT INTO users(id,username,email,status) VALUES($1,'secondname','second@example.com','active')",
    )
    .bind(user_id + 1)
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(
        constraint_name(
            sqlx::query(
                "INSERT INTO user_credentials(id,user_id,credential_type,credential_hash) VALUES($1,$2,'password','plaintext')",
            )
            .bind(credential_id + 2)
            .bind(user_id + 1)
            .execute(&pool)
            .await
            .unwrap_err(),
        )
        .as_deref(),
        Some("user_credentials_hash_format")
    );
    assert_eq!(
        constraint_name(
            sqlx::query(
                "INSERT INTO user_credentials(id,user_id,credential_type,credential_hash) VALUES($1,$2,'password',$3)",
            )
            .bind(credential_id)
            .bind(user_id + 100)
            .bind(&hash)
            .execute(&pool)
            .await
            .unwrap_err(),
        )
        .as_deref(),
        Some("user_credentials_user_id_fkey")
    );
    sqlx::query(
        "INSERT INTO user_credentials(id,user_id,credential_type,credential_hash) VALUES($1,$2,'password',$3)",
    )
    .bind(credential_id)
    .bind(user_id)
    .bind(&hash)
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(
        constraint_name(
            sqlx::query(
                "INSERT INTO user_credentials(id,user_id,credential_type,credential_hash) VALUES($1,$2,'password',$3)",
            )
            .bind(credential_id + 1)
            .bind(user_id)
            .bind(&hash)
            .execute(&pool)
            .await
            .unwrap_err(),
        )
        .as_deref(),
        Some("user_credentials_user_type_key")
    );
    assert_eq!(
        constraint_name(
            sqlx::query("DELETE FROM users WHERE id=$1")
                .bind(user_id)
                .execute(&pool)
                .await
                .unwrap_err(),
        )
        .as_deref(),
        Some("user_credentials_user_id_fkey")
    );
    let credential_columns: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM information_schema.columns WHERE table_schema='public' AND table_name='users' AND column_name IN ('password','credential_hash')",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(credential_columns, 0);
    let tenant_columns: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM information_schema.columns WHERE table_schema='public' AND table_name IN ('users','user_credentials') AND column_name='tenant_id'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(tenant_columns, 0);
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn tenant_membership_constraints_have_no_foreign_keys(pool: PgPool) {
    let tenant_id = 9007199254740993_i64;
    let member_id = tenant_id + 1_000;
    let user_id = tenant_id + 2_000;

    for id in [0_i64, -1_i64] {
        assert_eq!(
            constraint_name(
                sqlx::query("INSERT INTO tenants(id,code,name) VALUES($1,'invalid','Invalid')",)
                    .bind(id)
                    .execute(&pool)
                    .await
                    .unwrap_err(),
            )
            .as_deref(),
            Some("tenants_id_positive")
        );
    }
    assert_eq!(
        constraint_name(
            sqlx::query("INSERT INTO tenants(id,code,name) VALUES($1,' Bad Code ','Invalid')")
                .bind(tenant_id)
                .execute(&pool)
                .await
                .unwrap_err(),
        )
        .as_deref(),
        Some("tenants_code_format")
    );
    assert_eq!(
        constraint_name(
            sqlx::query("INSERT INTO tenants(id,code,name) VALUES($1,'valid','   ')")
                .bind(tenant_id)
                .execute(&pool)
                .await
                .unwrap_err(),
        )
        .as_deref(),
        Some("tenants_name_format")
    );
    assert_eq!(
        constraint_name(
            sqlx::query(
                "INSERT INTO tenants(id,code,name,status) VALUES($1,'valid','Valid','removed')",
            )
            .bind(tenant_id)
            .execute(&pool)
            .await
            .unwrap_err(),
        )
        .as_deref(),
        Some("tenants_status_valid")
    );
    sqlx::query("INSERT INTO tenants(id,code,name) VALUES($1,'acme','Acme')")
        .bind(tenant_id)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        constraint_name(
            sqlx::query("INSERT INTO tenants(id,code,name) VALUES($1,'acme','Duplicate')")
                .bind(tenant_id + 1)
                .execute(&pool)
                .await
                .unwrap_err(),
        )
        .as_deref(),
        Some("tenants_code_key")
    );
    sqlx::query(
        "INSERT INTO users(id,username,email,status) \
         VALUES($1,'tenantuser','tenant@example.com','active')",
    )
    .bind(user_id)
    .execute(&pool)
    .await
    .unwrap();

    for (id, tenant, user, status, expected) in [
        (
            0_i64,
            tenant_id,
            user_id,
            "active",
            "tenant_members_id_positive",
        ),
        (
            member_id,
            0_i64,
            user_id,
            "active",
            "tenant_members_tenant_id_positive",
        ),
        (
            member_id,
            tenant_id,
            0_i64,
            "active",
            "tenant_members_user_id_positive",
        ),
        (
            member_id,
            tenant_id,
            user_id,
            "archived",
            "tenant_members_status_valid",
        ),
    ] {
        assert_eq!(
            constraint_name(
                sqlx::query(
                    "INSERT INTO tenant_members(id,tenant_id,user_id,status) VALUES($1,$2,$3,$4)",
                )
                .bind(id)
                .bind(tenant)
                .bind(user)
                .bind(status)
                .execute(&pool)
                .await
                .unwrap_err(),
            )
            .as_deref(),
            Some(expected)
        );
    }

    sqlx::query("INSERT INTO tenant_members(id,tenant_id,user_id) VALUES($1,$2,$3)")
        .bind(member_id)
        .bind(tenant_id)
        .bind(user_id)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        constraint_name(
            sqlx::query("INSERT INTO tenant_members(id,tenant_id,user_id) VALUES($1,$2,$3)")
                .bind(member_id + 1)
                .bind(tenant_id)
                .bind(user_id)
                .execute(&pool)
                .await
                .unwrap_err(),
        )
        .as_deref(),
        Some("tenant_members_tenant_user_key")
    );

    let second_tenant = tenant_id + 10;
    sqlx::query("INSERT INTO tenants(id,code,name) VALUES($1,'second','Second')")
        .bind(second_tenant)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO tenant_members(id,tenant_id,user_id) VALUES($1,$2,$3)")
        .bind(member_id + 2)
        .bind(second_tenant)
        .bind(user_id)
        .execute(&pool)
        .await
        .unwrap();

    let foreign_keys: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM pg_constraint \
         WHERE conrelid IN ('tenants'::regclass, 'tenant_members'::regclass) \
           AND contype = 'f'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(foreign_keys, 0);
    let columns: Vec<String> = sqlx::query_scalar(
        "SELECT column_name FROM information_schema.columns \
         WHERE table_schema = 'public' AND table_name = 'tenant_members' \
         ORDER BY ordinal_position",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(
        columns,
        vec![
            "id",
            "tenant_id",
            "user_id",
            "status",
            "created_at",
            "updated_at"
        ]
    );
}

#[sqlx::test(migrations = false)]
async fn tenant_runtime_role_has_minimal_dml_and_no_ddl(pool: PgPool) {
    sqlx::query(
        "DO $$ BEGIN \
         IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 'iam_runtime') THEN \
             CREATE ROLE iam_runtime NOSUPERUSER NOCREATEDB NOCREATEROLE NOLOGIN NOBYPASSRLS; \
         END IF; \
         END $$",
    )
    .execute(&pool)
    .await
    .unwrap();
    migrate_up(&pool).await.unwrap();

    for (table, privilege) in [
        ("tenants", "DELETE"),
        ("tenants", "TRUNCATE"),
        ("tenant_members", "DELETE"),
        ("tenant_members", "TRUNCATE"),
    ] {
        let allowed: bool = sqlx::query_scalar("SELECT has_table_privilege('iam_runtime', $1, $2)")
            .bind(table)
            .bind(privilege)
            .fetch_one(&pool)
            .await
            .unwrap();
        assert!(
            !allowed,
            "iam_runtime unexpectedly has {privilege} on {table}"
        );
    }

    let mut connection = pool.acquire().await.unwrap();
    sqlx::query("SET ROLE iam_runtime")
        .execute(&mut *connection)
        .await
        .unwrap();
    sqlx::query("INSERT INTO tenants(id,code,name) VALUES(1001,'runtime','Runtime')")
        .execute(&mut *connection)
        .await
        .unwrap();
    sqlx::query(
        "UPDATE tenants SET name = 'Updated', status = 'disabled', updated_at = NOW() WHERE id = 1001",
    )
    .execute(&mut *connection)
    .await
    .unwrap();
    sqlx::query("INSERT INTO tenant_members(id,tenant_id,user_id) VALUES(2001,1001,3001)")
        .execute(&mut *connection)
        .await
        .unwrap();
    sqlx::query(
        "UPDATE tenant_members SET status = 'removed', updated_at = NOW() WHERE tenant_id = 1001 AND id = 2001",
    )
    .execute(&mut *connection)
    .await
    .unwrap();

    for statement in [
        "CREATE TABLE denied(id BIGINT)",
        "ALTER TABLE tenants ADD COLUMN denied INT",
        "DROP TABLE tenant_members",
        "TRUNCATE tenants",
        "DELETE FROM tenants WHERE id = 1001",
        "UPDATE tenants SET code = 'changed' WHERE id = 1001",
        "TRUNCATE tenant_members",
        "DELETE FROM tenant_members WHERE id = 2001",
        "UPDATE tenant_members SET id = 2002 WHERE id = 2001",
        "UPDATE tenant_members SET tenant_id = 1002 WHERE id = 2001",
        "UPDATE tenant_members SET user_id = 3002 WHERE id = 2001",
        "UPDATE tenant_members SET created_at = NOW() WHERE id = 2001",
    ] {
        assert!(
            sqlx::query(statement)
                .execute(&mut *connection)
                .await
                .is_err(),
            "permission check unexpectedly allowed: {statement}"
        );
    }
    sqlx::query("RESET ROLE")
        .execute(&mut *connection)
        .await
        .unwrap();
    let tenant_rows: i64 = sqlx::query_scalar("SELECT count(*) FROM tenants WHERE id = 1001")
        .fetch_one(&pool)
        .await
        .unwrap();
    let member_rows: i64 =
        sqlx::query_scalar("SELECT count(*) FROM tenant_members WHERE id = 2001")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(tenant_rows, 1);
    assert_eq!(member_rows, 1);
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn runtime_role_has_dml_but_no_ddl_on_user_tables(pool: PgPool) {
    sqlx::query("DO $$ BEGIN IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname='iam_user_credential_runtime_test') THEN CREATE ROLE iam_user_credential_runtime_test NOSUPERUSER NOCREATEDB NOCREATEROLE NOBYPASSRLS; END IF; END $$")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::raw_sql(
        "REVOKE CREATE ON SCHEMA public FROM PUBLIC;
         GRANT USAGE ON SCHEMA public TO iam_user_credential_runtime_test;
         GRANT SELECT, INSERT ON users TO iam_user_credential_runtime_test;
         GRANT UPDATE (email, display_name, status, updated_at) ON users TO iam_user_credential_runtime_test;
         GRANT SELECT, INSERT, DELETE ON user_credentials TO iam_user_credential_runtime_test;
         GRANT UPDATE (credential_hash, updated_at) ON user_credentials TO iam_user_credential_runtime_test;",
    )
    .execute(&pool)
    .await
    .unwrap();
    let mut connection = pool.acquire().await.unwrap();
    sqlx::query("SET ROLE iam_user_credential_runtime_test")
        .execute(&mut *connection)
        .await
        .unwrap();
    for statement in [
        "CREATE TABLE denied(id BIGINT)",
        "ALTER TABLE users ADD COLUMN denied INT",
        "DROP TABLE user_credentials",
        "DELETE FROM users WHERE id=1",
        "UPDATE users SET username='changed' WHERE id=1",
    ] {
        assert!(
            sqlx::query(statement)
                .execute(&mut *connection)
                .await
                .is_err(),
            "{statement}"
        );
    }
    sqlx::query("RESET ROLE")
        .execute(&mut *connection)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO users(id,username,email,status) VALUES(1,'validname','valid@example.com','active')",
    )
    .execute(&mut *connection)
    .await
    .unwrap();
    sqlx::query("UPDATE users SET display_name='Display',updated_at=NOW() WHERE id=1")
        .execute(&mut *connection)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO user_credentials(id,user_id,credential_type,credential_hash) VALUES(2,1,'password',$1)",
    )
    .bind(fixture_hash())
    .execute(&mut *connection)
    .await
    .unwrap();
    sqlx::query("UPDATE user_credentials SET credential_hash=$1,updated_at=NOW() WHERE id=2")
        .bind(["$", "argon2id$", "updated"].concat())
        .execute(&mut *connection)
        .await
        .unwrap();
    sqlx::query("DELETE FROM user_credentials WHERE id=2")
        .execute(&mut *connection)
        .await
        .unwrap();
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
