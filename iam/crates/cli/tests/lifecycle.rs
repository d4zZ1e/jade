#![cfg(unix)]
use sqlx::PgPool;
use std::{
    process::{Child, Command, Stdio},
    time::Duration,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const TEST_JWT_SECRET: &str = "lifecycle-cli-jwt-secret-20261228-abcdefghijkl";

struct ChildGuard(Child);
impl Drop for ChildGuard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
async fn request(port: u16, path: &str) -> String {
    let mut stream = tokio::net::TcpStream::connect((std::net::Ipv4Addr::LOCALHOST, port))
        .await
        .unwrap();
    stream
        .write_all(
            format!("GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
                .as_bytes(),
        )
        .await
        .unwrap();
    let mut output = String::new();
    stream.read_to_string(&mut output).await.unwrap();
    output
}
#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn serve_health_and_sigterm(pool: PgPool) {
    let before: i64 = sqlx::query_scalar("SELECT (SELECT count(*) FROM resources)+(SELECT count(*) FROM permissions)+(SELECT count(*) FROM roles)+(SELECT count(*) FROM role_permissions)")
        .fetch_one(&pool).await.unwrap();
    let mut url = url::Url::parse(
        &std::env::var("DATABASE_URL").expect("start scripts/test-db.sh and set DATABASE_URL"),
    )
    .unwrap();
    url.set_path(pool.connect_options().get_database().unwrap());
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    let mut child = ChildGuard(
        Command::new(env!("CARGO_BIN_EXE_api-server"))
            .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
            .env("APP_DATABASE__URL", url.as_str())
            .env("APP_SNOWFLAKE__WORKER_ID", "31")
            .env("APP_AUTH__JWT_SECRET", TEST_JWT_SECRET)
            .env("APP_LOG__FORMAT", "json")
            .env("APP_SERVER__SHUTDOWN_TIMEOUT_SECS", "2")
            .args(["serve", "--host", "127.0.0.1", "--port", &port.to_string()])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    while tokio::net::TcpStream::connect((std::net::Ipv4Addr::LOCALHOST, port))
        .await
        .is_err()
    {
        assert!(
            child.0.try_wait().unwrap().is_none(),
            "server exited before listening"
        );
        assert!(tokio::time::Instant::now() < deadline);
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(
        request(port, "/health/live")
            .await
            .starts_with("HTTP/1.1 200")
    );
    assert!(
        request(port, "/health/ready")
            .await
            .starts_with("HTTP/1.1 200")
    );
    let synchronized_rows: i64 = sqlx::query_scalar(
        "SELECT \
         (SELECT count(*) FROM resources) + \
         (SELECT count(*) FROM permissions) + \
         (SELECT count(*) FROM roles) + \
         (SELECT count(*) FROM role_permissions)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        synchronized_rows, before,
        "serve must not synchronize authorization catalog or system roles"
    );
    assert!(
        request(port, "/missing?access_token=SECRET_SENTINEL")
            .await
            .starts_with("HTTP/1.1 404")
    );
    // Disconnect PostgreSQL after startup; probes remain independent of
    // request-ID generation. Allow the process to reconnect during shutdown.
    let database = pool.connect_options().get_database().unwrap().to_owned();
    // SQLx generated this identifier; SQL identifiers cannot be bind parameters.
    // Double every embedded quote before constructing these two DDL statements.
    let quoted = database.replace('"', "\"\"");
    let admin = sqlx::PgPool::connect(&std::env::var("DATABASE_URL").unwrap())
        .await
        .unwrap();
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "ALTER DATABASE \"{quoted}\" ALLOW_CONNECTIONS false"
    )))
    .execute(&admin)
    .await
    .unwrap();
    sqlx::query("SELECT pg_terminate_backend(pid) FROM pg_stat_activity WHERE datname=$1 AND pid<>pg_backend_pid()")
        .bind(&database).execute(&admin).await.unwrap();
    assert!(
        request(port, "/health/live")
            .await
            .starts_with("HTTP/1.1 200")
    );
    let readiness = request(port, "/health/ready").await;
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "ALTER DATABASE \"{quoted}\" ALLOW_CONNECTIONS true"
    )))
    .execute(&admin)
    .await
    .unwrap();
    admin.close().await;
    assert!(readiness.starts_with("HTTP/1.1 503"));
    // ID generation is now independent of PostgreSQL.
    assert!(request(port, "/missing").await.starts_with("HTTP/1.1 404"));
    assert!(
        Command::new("kill")
            .args(["-TERM", &child.0.id().to_string()])
            .status()
            .unwrap()
            .success()
    );
    let deadline = tokio::time::Instant::now() + Duration::from_secs(3);
    loop {
        if let Some(status) = child.0.try_wait().unwrap() {
            assert!(status.success());
            break;
        }
        assert!(tokio::time::Instant::now() < deadline);
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let mut logs = String::new();
    std::io::Read::read_to_string(&mut child.0.stdout.take().unwrap(), &mut logs).unwrap();
    assert!(!logs.contains("SECRET_SENTINEL"));
    assert!(!logs.contains(TEST_JWT_SECRET));
    let events: Vec<serde_json::Value> = logs
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    for event in &events {
        assert_eq!(event["service"], "iam-api");
        assert_eq!(event["environment"], "development");
        assert_eq!(event["version"], "0.1.0");
    }
    let access = events
        .iter()
        .find(|event| event["event"] == "http.access")
        .unwrap();
    assert_eq!(access["status_code"], 404);
    assert_eq!(access["route"], "<unmatched>");
    assert!(
        access["request_id"]
            .as_str()
            .unwrap()
            .parse::<iam_http::RequestId>()
            .is_ok()
    );
}
#[sqlx::test(migrations = false)]
async fn serve_on_empty_database_fails_without_ddl_or_listener(pool: PgPool) {
    let mut url = url::Url::parse(&std::env::var("DATABASE_URL").unwrap()).unwrap();
    url.set_path(pool.connect_options().get_database().unwrap());
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    let mut child = ChildGuard(
        Command::new(env!("CARGO_BIN_EXE_api-server"))
            .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
            .env("APP_DATABASE__URL", url.as_str())
            .env("APP_SNOWFLAKE__WORKER_ID", "32")
            .env("APP_AUTH__JWT_SECRET", TEST_JWT_SECRET)
            .env("APP_LOG__FORMAT", "json")
            .args(["serve", "--host", "127.0.0.1", "--port", &port.to_string()])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    loop {
        if let Some(status) = child.0.try_wait().unwrap() {
            assert!(!status.success());
            break;
        }
        assert!(
            tokio::net::TcpStream::connect((std::net::Ipv4Addr::LOCALHOST, port))
                .await
                .is_err(),
            "serve must not automatically migrate and start listening"
        );
        assert!(tokio::time::Instant::now() < deadline);
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let tables:Vec<Option<String>>=sqlx::query_scalar("SELECT to_regclass(name)::text FROM unnest(ARRAY['public.audit_events','public.snowflake_workers','public._sqlx_migrations']) AS name").fetch_all(&pool).await.unwrap();
    assert!(tables.iter().all(Option::is_none));
}
