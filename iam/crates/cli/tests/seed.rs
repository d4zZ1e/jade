use sqlx::PgPool;
use std::process::{Command, Output, Stdio};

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
    assert_eq!((resources, permissions, roles, grants), (10, 29, 1, 19));
    assert_eq!(assignments, 1);
    let success_audits: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit_events \
         WHERE action = 'role.assign' AND result = 'success' AND actor_type = 'system'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(success_audits, 1);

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
    assert_eq!(assignments_after, 1);
    let failure_audits: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit_events \
         WHERE action = 'role.assign' AND result = 'failure' AND actor_type = 'system'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(failure_audits, 1);
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn concurrent_seeds_with_distinct_workers_converge(pool: PgPool) {
    let url = database_url(&pool);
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
        (10, 10, 29, 29, 1, 19)
    );
    let audits: i64 = sqlx::query_scalar("SELECT count(*) FROM audit_events")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(audits, 39);
}
