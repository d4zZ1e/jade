use sqlx::PgPool;
use std::process::{Command, Output, Stdio};

const INITIAL_SECRET: &str = "seed-initial-test-sensitive-sentinel";

#[sqlx::test(migrations = false)]
async fn migration_conflict_cli_reports_fixed_error_without_input_or_sql(pool: PgPool) {
    let mut connection = pool.acquire().await.unwrap().detach();
    iam_database::MIGRATOR
        .run_direct(Some(202612290001), &mut connection, false)
        .await
        .unwrap();
    drop(connection);
    sqlx::query("INSERT INTO users(id,username,email,display_name) VALUES(9001,'occupied','platform.admin@iam.invalid','migration-sensitive-sentinel')").execute(&pool).await.unwrap();
    let url = database_url(&pool);
    let output = Command::new(env!("CARGO_BIN_EXE_api-server"))
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
        .env("APP_DATABASE__URL", &url)
        .env_remove("APP_SNOWFLAKE__WORKER_ID")
        .env_remove("APP_AUTH__JWT_SECRET")
        .args(["migrate", "up"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert_redacted(&output);
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(combined.contains("migration failed"));
    for sensitive in [
        &url,
        "migration-sensitive-sentinel",
        "platform.admin@iam.invalid",
        "INSERT INTO",
        "initial_data$",
    ] {
        assert!(!combined.contains(sensitive));
    }
    let counts:(i64,i64,i64)=sqlx::query_as("SELECT (SELECT count(*) FROM users),(SELECT count(*) FROM tenants),(SELECT count(*) FROM audit_events)").fetch_one(&pool).await.unwrap();
    assert_eq!(counts, (1, 0, 0));
}

#[sqlx::test(migrations = false)]
async fn migration_cli_needs_no_worker_jwt_or_secret_and_repeated_up_keeps_audit(pool: PgPool) {
    let url = database_url(&pool);
    for command in ["up", "status", "up"] {
        let output = Command::new(env!("CARGO_BIN_EXE_api-server"))
            .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
            .env("APP_DATABASE__URL", &url)
            .env_remove("APP_SNOWFLAKE__WORKER_ID")
            .env_remove("APP_AUTH__JWT_SECRET")
            .args(["migrate", command])
            .output()
            .unwrap();
        assert!(output.status.success());
        assert_redacted(&output);
        if command == "status" {
            assert!(String::from_utf8_lossy(&output.stdout).contains("202612310001: applied"));
        }
        let audits: i64 = sqlx::query_scalar("SELECT count(*) FROM audit_events")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(audits, 74);
    }
    let output = Command::new(env!("CARGO_BIN_EXE_api-server"))
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
        .env("APP_DATABASE__URL", &url)
        .env_remove("APP_SNOWFLAKE__WORKER_ID")
        .env_remove("APP_AUTH__JWT_SECRET")
        .args(["migrate", "down", "--steps", "1"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert_redacted(&output);
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(combined.contains("migration failed"));
    assert!(!combined.contains("platform.admin@iam.invalid"));
    assert!(!combined.contains(&url));
}

fn assert_redacted(output: &Output) {
    for bytes in [&output.stdout, &output.stderr] {
        let text = String::from_utf8_lossy(bytes);
        assert!(!text.contains(INITIAL_SECRET));
        assert!(!text.contains("$argon2"));
        assert!(!text.contains("credential_hash"));
    }
}

async fn credential_snapshot(pool: &PgPool) -> Option<String> {
    sqlx::query_scalar("SELECT row_to_json(c)::text FROM user_credentials c")
        .fetch_optional(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn explicit_seed_creates_missing_credential_without_restoring_assignments(pool: PgPool) {
    let url = database_url(&pool);
    for worker in ["71", "72"] {
        let output = seed_command(&url, worker).output().unwrap();
        assert_success(&output);
        assert_redacted(&output);
        assert!(credential_snapshot(&pool).await.is_none());
    }
    let created = seed_command(&url, "73")
        .args(["--initial-admin-password", INITIAL_SECRET])
        .output()
        .unwrap();
    assert_success(&created);
    assert_redacted(&created);
    assert!(String::from_utf8_lossy(&created.stdout).contains("initial credential created"));
    let original = credential_snapshot(&pool).await;
    let repeated = seed_command(&url, "74")
        .args(["--initial-admin-password", "different-valid-initial-secret"])
        .output()
        .unwrap();
    assert_success(&repeated);
    assert_redacted(&repeated);
    assert!(String::from_utf8_lossy(&repeated.stdout).contains("already-exists"));
    assert!(credential_snapshot(&pool).await == original);
    sqlx::raw_sql("DELETE FROM user_credentials; DELETE FROM platform_user_roles;")
        .execute(&pool)
        .await
        .unwrap();
    let bare = seed_command(&url, "75").output().unwrap();
    assert_success(&bare);
    assert!(credential_snapshot(&pool).await.is_none());
    let recreated = seed_command(&url, "76")
        .args(["--initial-admin-password", INITIAL_SECRET])
        .output()
        .unwrap();
    assert_success(&recreated);
    assert_redacted(&recreated);
    assert!(credential_snapshot(&pool).await != original);
    let assignments: i64 = sqlx::query_scalar("SELECT count(*) FROM platform_user_roles")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(assignments, 0);
    let audits: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit_events WHERE action='credential.set' AND result='success'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(audits, 2);
    // Re-running migrate never repairs operational state or rotates the new credential.
    let before = credential_snapshot(&pool).await;
    sqlx::query("UPDATE tenants SET name='Operational label',status='disabled'")
        .execute(&pool)
        .await
        .unwrap();
    iam_database::migrate_up(&pool).await.unwrap();
    assert!(credential_snapshot(&pool).await == before);
    let state: (String, String) = sqlx::query_as("SELECT name,status FROM tenants")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(state, ("Operational label".into(), "disabled".into()));
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn credential_phase_failure_preserves_committed_catalog_and_records_failure(pool: PgPool) {
    sqlx::query("UPDATE resources SET name='Old name' WHERE code='platform:user'")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE users SET status='disabled' WHERE username='platform.admin'")
        .execute(&pool)
        .await
        .unwrap();
    let output = seed_command(&database_url(&pool), "77")
        .args(["--initial-admin-password", INITIAL_SECRET])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert_redacted(&output);
    assert!(credential_snapshot(&pool).await.is_none());
    let name: String = sqlx::query_scalar("SELECT name FROM resources WHERE code='platform:user'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(name, "Platform Users");
    let failures:i64=sqlx::query_scalar("SELECT count(*) FROM audit_events WHERE action='credential.set' AND actor_type='system' AND result='failure'").fetch_one(&pool).await.unwrap();
    assert_eq!(failures, 1);
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn seed_to_login_platform_access_uses_initial_tenant_membership(pool: PgPool) {
    use axum::{
        body::{Body, to_bytes},
        http::{Method, Request, StatusCode},
    };
    use iam_api::{AppState, Services};
    use iam_http::SnowflakeGenerator;
    use secrecy::SecretString;
    use serde_json::{Value, json};
    use std::sync::Arc;
    use tower::ServiceExt;
    let services = Arc::new(Services::new(
        pool.clone(),
        Arc::new(SnowflakeGenerator::new(78).unwrap()),
        SecretString::from("initial-flow-jwt-secret-at-least-32-bytes".to_owned()),
        1000,
    ));
    let router =
        iam_api::build_router(AppState { services }, iam_http::HttpOptions::default()).unwrap();
    async fn call(
        router: &axum::Router,
        method: Method,
        path: &str,
        body: Option<Value>,
        token: Option<&str>,
        tenant: Option<&str>,
    ) -> (StatusCode, Value) {
        let mut builder = Request::builder()
            .method(method)
            .uri(path)
            .header("content-type", "application/json");
        if let Some(token) = token {
            builder = builder.header("authorization", format!("Bearer {token}"));
        }
        if let Some(tenant) = tenant {
            builder = builder.header("x-tenant-id", tenant);
        }
        let response = router
            .clone()
            .oneshot(
                builder
                    .body(body.map_or_else(Body::empty, |v| Body::from(v.to_string())))
                    .unwrap(),
            )
            .await
            .unwrap();
        let status = response.status();
        let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        (
            status,
            serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        )
    }
    let login = json!({"username":"platform.admin","password":INITIAL_SECRET});
    assert_eq!(
        call(
            &router,
            Method::POST,
            "/api/v1/auth/login",
            Some(login.clone()),
            None,
            None
        )
        .await
        .0,
        StatusCode::UNAUTHORIZED
    );
    let output = seed_command(&database_url(&pool), "79")
        .args(["--initial-admin-password", INITIAL_SECRET])
        .output()
        .unwrap();
    assert_success(&output);
    assert_redacted(&output);
    let (status, body) = call(
        &router,
        Method::POST,
        "/api/v1/auth/login",
        Some(login),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let token = body["data"]["access_token"].as_str().unwrap();
    for path in ["/api/v1/users", "/api/v1/tenants"] {
        assert_eq!(
            call(&router, Method::GET, path, None, Some(token), None)
                .await
                .0,
            StatusCode::OK
        );
    }
    let (tenant, user, membership, member_role): (String, String, String, String) =
        sqlx::query_as(
            "SELECT t.id::text, u.id::text, tm.status, r.code \
             FROM tenants t CROSS JOIN users u \
             JOIN tenant_members tm ON tm.tenant_id = t.id AND tm.user_id = u.id \
             JOIN tenant_member_roles tmr ON tmr.tenant_id = tm.tenant_id AND tmr.member_id = tm.id \
             JOIN roles r ON r.id = tmr.role_id AND r.domain = tmr.domain \
             WHERE t.code = 'default' AND u.username = 'platform.admin'",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(
        (membership.as_str(), member_role.as_str()),
        ("active", "tenant_admin")
    );
    let audit_baseline: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit_events \
         WHERE tenant_id = $1 AND actor_type = 'system' AND actor_id IS NULL \
           AND action IN ('member.create', 'role.assign')",
    )
    .bind(tenant.parse::<i64>().unwrap())
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(audit_baseline, 2);
    assert_eq!(
        call(
            &router,
            Method::GET,
            "/api/v1/tenant/members",
            None,
            Some(token),
            Some(&tenant)
        )
        .await
        .0,
        StatusCode::UNAUTHORIZED
    );
    let removed_platform_route = call(
        &router,
        Method::GET,
        &format!("/api/v1/tenants/{tenant}/members"),
        None,
        Some(token),
        None,
    )
    .await;
    assert_eq!(removed_platform_route.0, StatusCode::NOT_FOUND);
    let output = seed_command(&database_url(&pool), "80")
        .args([
            "--tenant-admin-tenant-id",
            &tenant,
            "--tenant-admin-user-id",
            &user,
        ])
        .output()
        .unwrap();
    assert_success(&output);
    assert_redacted(&output);
    let audit_after_seed: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit_events \
         WHERE tenant_id = $1 AND actor_type = 'system' AND actor_id IS NULL \
           AND action IN ('member.create', 'role.assign')",
    )
    .bind(tenant.parse::<i64>().unwrap())
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(audit_after_seed, audit_baseline);
    assert_eq!(
        call(
            &router,
            Method::GET,
            "/api/v1/tenant/members",
            None,
            Some(token),
            Some(&tenant)
        )
        .await
        .0,
        StatusCode::UNAUTHORIZED
    );
    let scoped_login = json!({
        "username":"platform.admin",
        "password":INITIAL_SECRET
    });
    let (status, body) = call(
        &router,
        Method::POST,
        "/api/v1/auth/login",
        Some(scoped_login),
        None,
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let unscoped_token = body["data"]["access_token"].as_str().unwrap();
    let (status, body) = call(
        &router,
        Method::POST,
        "/api/v1/auth/switch-tenant",
        Some(json!({"tenant_id": tenant})),
        Some(unscoped_token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let scoped_token = body["data"]["access_token"].as_str().unwrap();
    assert_eq!(
        call(
            &router,
            Method::GET,
            "/api/v1/tenant/members",
            None,
            Some(scoped_token),
            Some(&tenant)
        )
        .await
        .0,
        StatusCode::OK
    );
    assert_eq!(
        call(
            &router,
            Method::GET,
            "/api/v1/tenant/members",
            None,
            Some(scoped_token),
            Some("not-an-id")
        )
        .await
        .0,
        StatusCode::OK
    );
}

fn database_url(pool: &PgPool) -> String {
    let mut url = url::Url::parse(&std::env::var("DATABASE_URL").unwrap()).unwrap();
    url.set_path(pool.connect_options().get_database().unwrap());
    url.to_string()
}

fn seed_command(url: &str, worker: &str) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_api-server"));
    command
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
        .env("APP_DATABASE__URL", url)
        .env("APP_SNOWFLAKE__WORKER_ID", worker)
        .env_remove("APP_AUTH__JWT_SECRET")
        .args(["seed"]);
    command
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "seed failed: stdout={} stderr={}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("synchronized"));
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn seed_is_idempotent_and_bootstrap_requires_active_user(pool: PgPool) {
    sqlx::query(
        "INSERT INTO users (id, username, email, status) VALUES \
         (1001, 'seed.active', 'seed.active@example.com', 'active'), \
         (1002, 'seed.disabled', 'seed.disabled@example.com', 'disabled')",
    )
    .execute(&pool)
    .await
    .unwrap();
    let url = database_url(&pool);
    let initial_audits: i64 = sqlx::query_scalar("SELECT count(*) FROM audit_events")
        .fetch_one(&pool)
        .await
        .unwrap();

    for worker in ["51", "52"] {
        let output = seed_command(&url, worker)
            .args(["--platform-admin-user-id", "1001"])
            .output()
            .unwrap();
        assert_success(&output);
    }

    let (resources, permissions, roles, grants, assignments): (i64, i64, i64, i64, i64) =
        sqlx::query_as(
            "SELECT \
             (SELECT count(*) FROM resources), \
             (SELECT count(*) FROM permissions), \
             (SELECT count(*) FROM roles WHERE is_system), \
             (SELECT count(*) FROM role_permissions), \
             (SELECT count(*) FROM platform_user_roles)",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!((resources, permissions, roles, grants), (10, 28, 2, 28));
    assert_eq!(assignments, 2);
    let success_audits: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit_events \
         WHERE action = 'role.assign' AND result = 'success' AND actor_type = 'system'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(success_audits, 3);

    let rejected = seed_command(&url, "53")
        .args(["--platform-admin-user-id", "1002"])
        .output()
        .unwrap();
    assert!(!rejected.status.success());
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&rejected.stdout),
        String::from_utf8_lossy(&rejected.stderr)
    );
    assert!(combined.contains("ROLE.ASSIGNMENT_TARGET_INVALID"));
    let assignments_after: i64 = sqlx::query_scalar("SELECT count(*) FROM platform_user_roles")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(assignments_after, 2);
    let failure_audits: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit_events \
         WHERE action = 'role.assign' AND result = 'failure' AND actor_type = 'system'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(failure_audits, 1);
    assert_eq!(
        initial_audits + 2,
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM audit_events")
            .fetch_one(&pool)
            .await
            .unwrap()
    );
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn trusted_seed_bootstraps_tenant_admin_once_and_preserves_disabled_state(pool: PgPool) {
    let (tenant, user): (String, String) = sqlx::query_as(
        "SELECT t.id::text, u.id::text FROM tenants t CROSS JOIN users u \
         WHERE t.code = 'default' AND u.username = 'platform.admin'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let url = database_url(&pool);
    let initial_events: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit_events \
         WHERE tenant_id = (SELECT id FROM tenants WHERE code = 'default') \
           AND actor_type = 'system' AND actor_id IS NULL \
           AND action IN ('member.create', 'role.assign')",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(initial_events, 2);
    for worker in ["81", "82"] {
        let output = seed_command(&url, worker)
            .args([
                "--tenant-admin-tenant-id",
                &tenant,
                "--tenant-admin-user-id",
                &user,
            ])
            .output()
            .unwrap();
        assert_success(&output);
        assert_redacted(&output);
    }

    let tenant_id: i64 = tenant.parse().unwrap();
    let user_id: i64 = user.parse().unwrap();
    let relation: (String, String) = sqlx::query_as(
        "SELECT tm.status, r.code FROM tenant_members tm \
         JOIN tenant_member_roles tmr ON tmr.tenant_id = tm.tenant_id AND tmr.member_id = tm.id \
         JOIN roles r ON r.id = tmr.role_id AND r.domain = tmr.domain \
         WHERE tm.tenant_id = $1 AND tm.user_id = $2",
    )
    .bind(tenant_id)
    .bind(user_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(relation, ("active".into(), "tenant_admin".into()));
    let events: Vec<(String, Option<i64>, Option<i64>)> = sqlx::query_as(
        "SELECT action, actor_id, tenant_id FROM audit_events \
         WHERE tenant_id = $1 AND actor_type = 'system' AND actor_id IS NULL \
           AND action IN ('member.create', 'role.assign') ORDER BY action",
    )
    .bind(tenant_id)
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(
        events,
        vec![
            ("member.create".into(), None, Some(tenant_id)),
            ("role.assign".into(), None, Some(tenant_id)),
        ]
    );

    sqlx::query(
        "UPDATE tenant_members SET status = 'disabled' WHERE tenant_id = $1 AND user_id = $2",
    )
    .bind(tenant_id)
    .bind(user_id)
    .execute(&pool)
    .await
    .unwrap();
    let rejected = seed_command(&url, "83")
        .args([
            "--tenant-admin-tenant-id",
            &tenant,
            "--tenant-admin-user-id",
            &user,
        ])
        .output()
        .unwrap();
    assert!(!rejected.status.success());
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&rejected.stdout),
        String::from_utf8_lossy(&rejected.stderr)
    );
    assert!(combined.contains("ROLE.ASSIGNMENT_TARGET_INVALID"));
    let state: (String, i64, i64) = sqlx::query_as(
        "SELECT tm.status, \
         (SELECT count(*) FROM tenant_members WHERE tenant_id = $1 AND user_id = $2), \
         (SELECT count(*) FROM tenant_member_roles WHERE tenant_id = $1 AND member_id = tm.id) \
         FROM tenant_members tm WHERE tm.tenant_id = $1 AND tm.user_id = $2",
    )
    .bind(tenant_id)
    .bind(user_id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(state, ("disabled".into(), 1, 1));
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn concurrent_seeds_with_distinct_workers_converge(pool: PgPool) {
    let url = database_url(&pool);
    let initial_audits: i64 = sqlx::query_scalar("SELECT count(*) FROM audit_events")
        .fetch_one(&pool)
        .await
        .unwrap();
    let spawn = |worker: &str| {
        seed_command(&url, worker)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap()
    };
    let first = spawn("61");
    let second = spawn("62");
    let first = first.wait_with_output().unwrap();
    let second = second.wait_with_output().unwrap();
    assert_success(&first);
    assert_success(&second);

    let (resources, distinct_resources, permissions, distinct_permissions, roles, grants): (
        i64,
        i64,
        i64,
        i64,
        i64,
        i64,
    ) = sqlx::query_as(
        "SELECT \
         (SELECT count(*) FROM resources), \
         (SELECT count(DISTINCT code) FROM resources), \
         (SELECT count(*) FROM permissions), \
         (SELECT count(DISTINCT code) FROM permissions), \
         (SELECT count(*) FROM roles WHERE code = 'platform_admin'), \
         (SELECT count(*) FROM role_permissions)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        (
            resources,
            distinct_resources,
            permissions,
            distinct_permissions,
            roles,
            grants
        ),
        (10, 10, 28, 28, 1, 28)
    );
    let audits: i64 = sqlx::query_scalar("SELECT count(*) FROM audit_events")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(audits, initial_audits);
}
