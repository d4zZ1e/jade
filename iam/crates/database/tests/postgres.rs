use iam_database::{
    DbError, MIGRATOR, PgPoolOptions, migrate_down, migrate_up, migration_status, verify_schema,
};
use sqlx::{PgPool, Row};
use std::time::Duration;

#[sqlx::test(migrations = false)]
async fn migration_lifecycle(pool: PgPool) {
    historical_up(&pool).await.unwrap();
    assert_eq!(migration_status(&pool).await.unwrap().len(), 8);
    assert_eq!(verify_schema(&pool).await, Err(DbError::Migration));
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
    for table in [
        "resources",
        "permissions",
        "roles",
        "role_permissions",
        "tenant_member_roles",
        "platform_user_roles",
    ] {
        let exists: Option<String> = sqlx::query_scalar("SELECT to_regclass($1)::text")
            .bind(format!("public.{table}"))
            .fetch_one(&pool)
            .await
            .unwrap();
        assert!(exists.is_some(), "missing table {table}");
    }
    assert_eq!(audit_request_id_type(&pool).await, "uuid");
    migrate_down(&pool, 1).await.unwrap();
    for table in [
        "resources",
        "permissions",
        "roles",
        "role_permissions",
        "tenant_member_roles",
        "platform_user_roles",
    ] {
        let exists: Option<String> = sqlx::query_scalar("SELECT to_regclass($1)::text")
            .bind(format!("public.{table}"))
            .fetch_one(&pool)
            .await
            .unwrap();
        assert!(exists.is_none(), "rollback kept table {table}");
    }
    assert_eq!(verify_schema(&pool).await, Err(DbError::Migration));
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
    historical_up(&pool).await.unwrap();
    let (a, b) = tokio::join!(historical_up(&pool), historical_up(&pool));
    a.unwrap();
    b.unwrap();
    migrate_down(&pool, 6).await.unwrap();
    assert!(
        migration_status(&pool)
            .await
            .unwrap()
            .iter()
            .all(|(_, done)| !*done)
    );
    historical_up(&pool).await.unwrap();
    sqlx::query("UPDATE _sqlx_migrations SET success=false")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(historical_up(&pool).await, Err(DbError::Migration));
    assert_eq!(migration_status(&pool).await, Err(DbError::Migration));
    sqlx::query("UPDATE _sqlx_migrations SET success=true")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE _sqlx_migrations SET checksum = decode('00','hex')")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(historical_up(&pool).await, Err(DbError::Migration));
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
    ensure_runtime_role(&pool).await;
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

async fn ensure_runtime_role(pool: &PgPool) {
    let mut tx = pool.begin().await.unwrap();
    sqlx::query("SELECT pg_advisory_xact_lock(918273645)")
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query(
        "DO $$ BEGIN \
         IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 'iam_runtime') THEN \
             CREATE ROLE iam_runtime NOSUPERUSER NOCREATEDB NOCREATEROLE NOLOGIN NOBYPASSRLS; \
         END IF; \
         END $$",
    )
    .execute(&mut *tx)
    .await
    .unwrap();
    tx.commit().await.unwrap();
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
    let generator = iam_http::SnowflakeGenerator::new(1).unwrap();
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

fn constraint_in(error: sqlx::Error, expected: &[&str]) -> bool {
    constraint_name(error).is_some_and(|name| expected.contains(&name.as_str()))
}

#[sqlx::test(migrator = "HISTORICAL_MIGRATOR")]
async fn authorization_schema_constraints(pool: PgPool) {
    sqlx::query(
        "INSERT INTO tenants(id,code,name) VALUES (1001,'tenant-a','Tenant A'), (1002,'tenant-b','Tenant B')",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO users(id,username,email,status) VALUES (2001,'authfixture','authfixture@example.com','active')",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO tenant_members(id,tenant_id,user_id) VALUES (3001,1001,2001), (3002,1002,2001)")
        .execute(&pool)
        .await
        .unwrap();

    sqlx::query(
        "INSERT INTO resources(id,code,name,scope) VALUES \
         (4001,'iam:role','Role','tenant'), (4002,'platform:tenant','Tenant','platform')",
    )
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(
        constraint_name(
            sqlx::query(
                "INSERT INTO resources(id,code,name,scope) VALUES (4003,'iam:role','Dup','tenant')",
            )
            .execute(&pool)
            .await
            .unwrap_err()
        )
        .as_deref(),
        Some("resources_code_key")
    );
    for (id, code, scope, status, expected) in [
        (
            4004_i64,
            "IAM:role",
            "tenant",
            "active",
            "resources_code_format",
        ),
        (
            4005,
            "iam:role",
            "global",
            "active",
            "resources_scope_valid",
        ),
        (
            4006,
            "iam:role",
            "tenant",
            "removed",
            "resources_status_valid",
        ),
    ] {
        assert_eq!(
            constraint_name(
                sqlx::query(
                    "INSERT INTO resources(id,code,name,scope,status) VALUES ($1,$2,'Bad',$3,$4)",
                )
                .bind(id)
                .bind(code)
                .bind(scope)
                .bind(status)
                .execute(&pool)
                .await
                .unwrap_err()
            )
            .as_deref(),
            Some(expected)
        );
    }
    assert_eq!(
        constraint_name(
            sqlx::query(
                "INSERT INTO resources(id,code,name,scope) VALUES (0,'iam:x','X','tenant')"
            )
            .execute(&pool)
            .await
            .unwrap_err()
        )
        .as_deref(),
        Some("resources_id_positive")
    );

    sqlx::query(
        "INSERT INTO permissions(id,resource_id,action,code) VALUES \
         (5001,4001,'read','iam:role:read'), (5002,4002,'read','platform:tenant:read')",
    )
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(
        constraint_name(
            sqlx::query(
                "INSERT INTO permissions(id,resource_id,action,code) VALUES \
                 (5003,4001,'write','iam:role:read')",
            )
            .execute(&pool)
            .await
            .unwrap_err()
        )
        .as_deref(),
        Some("permissions_code_key")
    );
    assert_eq!(
        constraint_name(
            sqlx::query(
                "INSERT INTO permissions(id,resource_id,action,code) VALUES \
                 (5004,4001,'read','iam:role:read2')",
            )
            .execute(&pool)
            .await
            .unwrap_err()
        )
        .as_deref(),
        Some("permissions_resource_action_key")
    );
    for (id, resource, action, code, expected) in [
        (
            5005_i64,
            4001,
            "read",
            "iam:role:read:extra",
            "permissions_code_format",
        ),
        (
            5006,
            4001,
            "Wild*",
            "iam:role:read3",
            "permissions_action_format",
        ),
    ] {
        let result =
            sqlx::query("INSERT INTO permissions(id,resource_id,action,code) VALUES ($1,$2,$3,$4)")
                .bind(id)
                .bind(resource)
                .bind(action)
                .bind(code)
                .execute(&pool)
                .await;
        assert_eq!(
            constraint_name(result.unwrap_err()).as_deref(),
            Some(expected)
        );
    }
    assert_eq!(
        constraint_name(
            sqlx::query(
                "INSERT INTO permissions(id,resource_id,action,code) VALUES \
                 (5008,9999,'read','iam:role:readb')",
            )
            .execute(&pool)
            .await
            .unwrap_err()
        )
        .as_deref(),
        Some("permissions_resource_fkey")
    );
    sqlx::query(
        "INSERT INTO permissions(id,resource_id,action,code,status) VALUES \
         (5009,4001,'write','iam:role:write','disabled')",
    )
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(
        constraint_name(
            sqlx::query(
                "INSERT INTO permissions(id,resource_id,action,code) VALUES \
                 (5011,4001,'write','iam:role:write2')",
            )
            .execute(&pool)
            .await
            .unwrap_err()
        )
        .as_deref(),
        Some("permissions_resource_action_key")
    );
    assert_eq!(
        constraint_name(
            sqlx::query(
                "INSERT INTO permissions(id,resource_id,action,code,status) VALUES \
                 (5010,4001,'delete','iam:role:delete','removed')",
            )
            .execute(&pool)
            .await
            .unwrap_err()
        )
        .as_deref(),
        Some("permissions_status_valid")
    );

    sqlx::query(
        "INSERT INTO roles(id,tenant_id,domain,code,name) VALUES \
         (6001,1001,'tenant:1001','admin','Admin A'), \
         (6002,1002,'tenant:1002','admin','Admin B'), \
         (6003,NULL,'platform','platform_admin','Platform Admin')",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO roles(id,tenant_id,domain,code,name,is_system) VALUES \
         (6004,1001,'tenant:1001','tenant_admin','Tenant Admin',TRUE)",
    )
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(
        constraint_name(
            sqlx::query(
                "INSERT INTO roles(id,tenant_id,domain,code,name) VALUES \
                 (6005,1001,'tenant:1001','admin','Dup')",
            )
            .execute(&pool)
            .await
            .unwrap_err()
        )
        .as_deref(),
        Some("roles_domain_code_key")
    );
    assert_eq!(
        constraint_name(
            sqlx::query(
                "INSERT INTO roles(id,tenant_id,domain,code,name) VALUES \
                 (6012,1001,'tenant:1001','ADMIN','Uppercase')",
            )
            .execute(&pool)
            .await
            .unwrap_err()
        )
        .as_deref(),
        Some("roles_code_format")
    );
    for (id, tenant, domain, expected) in [
        (
            6006_i64,
            Some(1001_i64),
            "tenant:1002",
            "roles_domain_matches_tenant",
        ),
        (6007, None, "tenant:1001", "roles_domain_matches_tenant"),
        (6008, Some(1001), "platform", "roles_domain_matches_tenant"),
    ] {
        let result = sqlx::query(
            "INSERT INTO roles(id,tenant_id,domain,code,name) VALUES ($1,$2,$3,'mixed','Mixed')",
        )
        .bind(id)
        .bind(tenant)
        .bind(domain)
        .execute(&pool)
        .await;
        assert_eq!(
            constraint_name(result.unwrap_err()).as_deref(),
            Some(expected)
        );
    }
    assert_eq!(
        constraint_name(
            sqlx::query(
                "INSERT INTO roles(id,tenant_id,domain,code,name,version) VALUES \
                 (6009,1001,'tenant:1001','zero_version','Zero',0)",
            )
            .execute(&pool)
            .await
            .unwrap_err()
        )
        .as_deref(),
        Some("roles_version_positive")
    );
    assert_eq!(
        constraint_name(
            sqlx::query(
                "INSERT INTO roles(id,tenant_id,domain,code,name,status) VALUES \
                 (6010,1001,'tenant:1001','bad_status','Bad','removed')",
            )
            .execute(&pool)
            .await
            .unwrap_err()
        )
        .as_deref(),
        Some("roles_status_valid")
    );
    assert_eq!(
        constraint_name(
            sqlx::query(
                "INSERT INTO roles(id,tenant_id,domain,code,name) VALUES \
                 (6011,9999,'tenant:9999','missing_tenant','Missing')",
            )
            .execute(&pool)
            .await
            .unwrap_err()
        )
        .as_deref(),
        Some("roles_tenant_fkey")
    );

    sqlx::query(
        "INSERT INTO role_permissions(id,tenant_id,domain,role_id,permission_id,granted_by) VALUES \
         (7001,1001,'tenant:1001',6001,5001,2001), \
         (7002,NULL,'platform',6003,5002,2001)",
    )
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(
        constraint_name(
            sqlx::query(
                "INSERT INTO role_permissions(id,tenant_id,domain,role_id,permission_id,granted_by) \
                 VALUES (7003,1001,'tenant:1001',6001,5001,2001)",
            )
            .execute(&pool)
            .await
            .unwrap_err()
        )
        .as_deref(),
        Some("role_permissions_grant_key")
    );
    let cross = sqlx::query(
        "INSERT INTO role_permissions(id,tenant_id,domain,role_id,permission_id,granted_by) \
         VALUES (7004,1001,'tenant:1001',6002,5001,2001)",
    )
    .execute(&pool)
    .await
    .unwrap_err();
    assert!(constraint_in(
        cross,
        &[
            "role_permissions_role_domain_fkey",
            "role_permissions_role_tenant_fkey"
        ]
    ));
    let platform_mix = sqlx::query(
        "INSERT INTO role_permissions(id,tenant_id,domain,role_id,permission_id,granted_by) \
         VALUES (7005,NULL,'platform',6001,5001,2001)",
    )
    .execute(&pool)
    .await
    .unwrap_err();
    assert!(constraint_in(
        platform_mix,
        &["role_permissions_role_domain_fkey"]
    ));
    let tenant_platform_role = sqlx::query(
        "INSERT INTO role_permissions(id,tenant_id,domain,role_id,permission_id,granted_by) \
         VALUES (7006,1001,'tenant:1001',6003,5001,2001)",
    )
    .execute(&pool)
    .await
    .unwrap_err();
    assert!(constraint_in(
        tenant_platform_role,
        &["role_permissions_role_domain_fkey"]
    ));

    sqlx::query(
        "INSERT INTO tenant_member_roles(id,tenant_id,domain,member_id,role_id,assigned_by) VALUES \
         (8001,1001,'tenant:1001',3001,6001,2001)",
    )
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(
        constraint_name(
            sqlx::query(
                "INSERT INTO tenant_member_roles(id,tenant_id,domain,member_id,role_id,assigned_by) \
                 VALUES (8002,1001,'tenant:1001',3001,6001,2001)",
            )
            .execute(&pool)
            .await
            .unwrap_err()
        )
        .as_deref(),
        Some("tenant_member_roles_assign_key")
    );
    let cross_member = sqlx::query(
        "INSERT INTO tenant_member_roles(id,tenant_id,domain,member_id,role_id,assigned_by) \
         VALUES (8003,1001,'tenant:1001',3002,6001,2001)",
    )
    .execute(&pool)
    .await
    .unwrap_err();
    assert!(constraint_in(
        cross_member,
        &[
            "tenant_member_roles_member_fkey",
            "tenant_member_roles_role_domain_fkey"
        ]
    ));
    let cross_role = sqlx::query(
        "INSERT INTO tenant_member_roles(id,tenant_id,domain,member_id,role_id,assigned_by) \
         VALUES (8004,1001,'tenant:1001',3001,6002,2001)",
    )
    .execute(&pool)
    .await
    .unwrap_err();
    assert!(constraint_in(
        cross_role,
        &[
            "tenant_member_roles_role_domain_fkey",
            "tenant_member_roles_role_tenant_fkey"
        ]
    ));
    let tenant_platform = sqlx::query(
        "INSERT INTO tenant_member_roles(id,tenant_id,domain,member_id,role_id,assigned_by) \
         VALUES (8005,1001,'tenant:1001',3001,6003,2001)",
    )
    .execute(&pool)
    .await
    .unwrap_err();
    assert!(constraint_in(
        tenant_platform,
        &["tenant_member_roles_role_domain_fkey"]
    ));

    sqlx::query(
        "INSERT INTO platform_user_roles(id,user_id,domain,role_id,assigned_by) VALUES \
         (9001,2001,'platform',6003,2001)",
    )
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(
        constraint_name(
            sqlx::query(
                "INSERT INTO platform_user_roles(id,user_id,domain,role_id,assigned_by) \
                 VALUES (9002,2001,'platform',6003,2001)",
            )
            .execute(&pool)
            .await
            .unwrap_err()
        )
        .as_deref(),
        Some("platform_user_roles_assign_key")
    );
    let platform_tenant_role = sqlx::query(
        "INSERT INTO platform_user_roles(id,user_id,domain,role_id,assigned_by) \
         VALUES (9003,2001,'platform',6001,2001)",
    )
    .execute(&pool)
    .await
    .unwrap_err();
    assert!(constraint_in(
        platform_tenant_role,
        &["platform_user_roles_role_domain_fkey"]
    ));
    assert_eq!(
        constraint_name(
            sqlx::query(
                "INSERT INTO platform_user_roles(id,user_id,domain,role_id,assigned_by) \
                 VALUES (9004,2001,'tenant:1001',6001,2001)",
            )
            .execute(&pool)
            .await
            .unwrap_err()
        )
        .as_deref(),
        Some("platform_user_roles_domain_platform")
    );
    assert_eq!(
        constraint_name(
            sqlx::query(
                "INSERT INTO platform_user_roles(id,user_id,domain,role_id,assigned_by) \
                 VALUES (9005,9999,'platform',6003,2001)",
            )
            .execute(&pool)
            .await
            .unwrap_err()
        )
        .as_deref(),
        Some("platform_user_roles_user_fkey")
    );

    let system_delete = sqlx::query("DELETE FROM roles WHERE id = 6004")
        .execute(&pool)
        .await
        .unwrap_err();
    assert!(
        system_delete
            .to_string()
            .contains("system roles cannot be deleted")
    );

    let composite_exists: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM pg_constraint \
         WHERE conrelid = 'tenant_members'::regclass \
           AND conname = 'tenant_members_tenant_id_id_key')",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(composite_exists);

    // Non-system roles with relations are restricted until cleaned up.
    assert!(
        sqlx::query("DELETE FROM roles WHERE id = 6001")
            .execute(&pool)
            .await
            .is_err()
    );
    sqlx::query("DELETE FROM tenant_member_roles WHERE role_id = 6001")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM role_permissions WHERE role_id = 6001")
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        sqlx::query("DELETE FROM roles WHERE id = 6001")
            .execute(&pool)
            .await
            .unwrap()
            .rows_affected(),
        1
    );
}

#[sqlx::test(migrations = false)]
async fn authorization_runtime_role_has_minimal_dml_and_no_ddl(pool: PgPool) {
    ensure_runtime_role(&pool).await;
    historical_up(&pool).await.unwrap();
    sqlx::raw_sql("GRANT USAGE ON SCHEMA public TO iam_runtime;")
        .execute(&pool)
        .await
        .unwrap();

    for (table, privilege) in [
        ("resources", "DELETE"),
        ("resources", "TRUNCATE"),
        ("permissions", "DELETE"),
        ("permissions", "TRUNCATE"),
        ("roles", "TRUNCATE"),
        ("role_permissions", "UPDATE"),
        ("role_permissions", "TRUNCATE"),
        ("tenant_member_roles", "UPDATE"),
        ("tenant_member_roles", "TRUNCATE"),
        ("platform_user_roles", "UPDATE"),
        ("platform_user_roles", "TRUNCATE"),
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
    for (table, column, privilege, expected) in [
        ("roles", "name", "UPDATE", true),
        ("roles", "version", "UPDATE", true),
        ("roles", "code", "UPDATE", false),
        ("roles", "tenant_id", "UPDATE", false),
        ("roles", "domain", "UPDATE", false),
        ("roles", "is_system", "UPDATE", false),
        ("roles", "created_at", "UPDATE", false),
        ("resources", "description", "UPDATE", true),
        ("resources", "code", "UPDATE", false),
        ("resources", "scope", "UPDATE", false),
        ("permissions", "status", "UPDATE", true),
        ("permissions", "code", "UPDATE", false),
        ("permissions", "resource_id", "UPDATE", false),
    ] {
        let allowed: bool =
            sqlx::query_scalar("SELECT has_column_privilege('iam_runtime', $1, $2, $3)")
                .bind(table)
                .bind(column)
                .bind(privilege)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(allowed, expected, "{privilege} on {table}.{column}");
    }

    let mut connection = pool.acquire().await.unwrap();
    sqlx::query("SET ROLE iam_runtime")
        .execute(&mut *connection)
        .await
        .unwrap();
    sqlx::raw_sql(
        "INSERT INTO tenants(id,code,name) VALUES (1001,'runtime-a','Runtime A'), (1002,'runtime-b','Runtime B'); \
         INSERT INTO users(id,username,email,status) VALUES (2001,'runtime.user','runtime.user@example.com','active'); \
         INSERT INTO tenant_members(id,tenant_id,user_id) VALUES (3001,1001,2001), (3002,1002,2001); \
         INSERT INTO resources(id,code,name,scope,description) VALUES (4001,'iam:role','Role','tenant','desc'); \
         UPDATE resources SET name='Role Updated', description='changed', status='disabled', updated_at=NOW() WHERE id=4001; \
         UPDATE resources SET status='active', updated_at=NOW() WHERE id=4001; \
         INSERT INTO permissions(id,resource_id,action,code,description) VALUES (5001,4001,'read','iam:role:read','desc'); \
         UPDATE permissions SET description='changed', status='disabled', updated_at=NOW() WHERE id=5001; \
         INSERT INTO roles(id,tenant_id,domain,code,name,description) VALUES \
             (6001,1001,'tenant:1001','admin','Admin','desc'), \
             (6002,NULL,'platform','platform_admin','Platform Admin',NULL), \
             (6003,1002,'tenant:1002','tenant_admin','Tenant Admin',NULL); \
         UPDATE roles SET name='Admin Updated', description='changed', status='disabled', updated_at=NOW(), version=version+1 WHERE id=6001; \
         INSERT INTO role_permissions(id,tenant_id,domain,role_id,permission_id,granted_by) VALUES (7001,1001,'tenant:1001',6001,5001,2001); \
         INSERT INTO tenant_member_roles(id,tenant_id,domain,member_id,role_id,assigned_by) VALUES (8001,1001,'tenant:1001',3001,6001,2001); \
         INSERT INTO platform_user_roles(id,user_id,domain,role_id,assigned_by) VALUES (9001,2001,'platform',6002,2001);",
    )
    .execute(&mut *connection)
    .await
    .unwrap();

    let cross_tenant = sqlx::query(
        "INSERT INTO tenant_member_roles(id,tenant_id,domain,member_id,role_id,assigned_by) \
         VALUES (8002,1001,'tenant:1001',3002,6001,2001)",
    )
    .execute(&mut *connection)
    .await
    .unwrap_err();
    assert!(constraint_in(
        cross_tenant,
        &[
            "tenant_member_roles_member_fkey",
            "tenant_member_roles_role_domain_fkey",
        ]
    ));

    for statement in [
        "CREATE TABLE denied(id BIGINT)",
        "ALTER TABLE roles ADD COLUMN denied INT",
        "DROP TABLE roles",
        "TRUNCATE roles",
        "TRUNCATE resources",
        "TRUNCATE permissions",
        "TRUNCATE role_permissions",
        "TRUNCATE tenant_member_roles",
        "TRUNCATE platform_user_roles",
        "DELETE FROM resources WHERE id = 4001",
        "DELETE FROM permissions WHERE id = 5001",
        "UPDATE roles SET is_system = TRUE WHERE id = 6001",
        "UPDATE roles SET code = 'changed' WHERE id = 6001",
        "UPDATE roles SET tenant_id = 1002 WHERE id = 6001",
        "UPDATE roles SET domain = 'tenant:1002' WHERE id = 6001",
        "UPDATE roles SET id = 6100 WHERE id = 6001",
        "UPDATE roles SET created_at = NOW() WHERE id = 6001",
        "UPDATE resources SET code = 'iam:changed' WHERE id = 4001",
        "UPDATE resources SET scope = 'platform' WHERE id = 4001",
        "UPDATE permissions SET code = 'iam:role:write' WHERE id = 5001",
        "UPDATE permissions SET resource_id = 4002 WHERE id = 5001",
        "UPDATE permissions SET action = 'write' WHERE id = 5001",
    ] {
        assert!(
            sqlx::query(statement)
                .execute(&mut *connection)
                .await
                .is_err(),
            "iam_runtime unexpectedly allowed: {statement}"
        );
    }

    // System-role deletion is rejected by the trigger even though DELETE is
    // granted for ordinary roles.
    let mut tx = pool.begin().await.unwrap();
    sqlx::query("SET LOCAL ROLE iam_runtime")
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query("INSERT INTO roles(id,tenant_id,domain,code,name,is_system) VALUES (6010,1001,'tenant:1001','protected_admin','Protected',TRUE)")
        .execute(&mut *tx)
        .await
        .unwrap();
    let system_delete = sqlx::query("DELETE FROM roles WHERE id = 6010")
        .execute(&mut *tx)
        .await
        .unwrap_err();
    assert!(
        system_delete
            .to_string()
            .contains("system roles cannot be deleted")
    );
    tx.rollback().await.unwrap();

    for statement in [
        "DELETE FROM role_permissions WHERE id = 7001",
        "DELETE FROM tenant_member_roles WHERE id = 8001",
        "DELETE FROM platform_user_roles WHERE id = 9001",
        "DELETE FROM roles WHERE id = 6001",
    ] {
        sqlx::query(statement)
            .execute(&mut *connection)
            .await
            .unwrap();
    }
    sqlx::query("RESET ROLE")
        .execute(&mut *connection)
        .await
        .unwrap();

    let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM roles WHERE id = 6003")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(rows, 1);
    let remaining_permissions: i64 =
        sqlx::query_scalar("SELECT count(*) FROM permissions WHERE id = 5001")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(remaining_permissions, 1);
}

// Historical lifecycle deliberately stops before the irreversible production dataset.
async fn historical_up(pool: &PgPool) -> Result<(), DbError> {
    let mut connection = pool.acquire().await.unwrap().detach();
    MIGRATOR
        .run_direct(Some(202612290001), &mut connection, false)
        .await
        .map_err(|_| DbError::Migration)
}

static HISTORICAL_MIGRATOR: std::sync::LazyLock<sqlx::migrate::Migrator> =
    std::sync::LazyLock::new(|| sqlx::migrate::Migrator {
        migrations: std::borrow::Cow::Owned(
            MIGRATOR
                .iter()
                .filter(|migration| migration.version <= 202612290001)
                .cloned()
                .collect(),
        ),
        ..sqlx::migrate::Migrator::DEFAULT
    });
