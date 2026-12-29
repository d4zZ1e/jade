use std::process::Command;

#[test]
fn secret_parse_failures_are_redacted_before_configuration_or_network() {
    let sentinel = "process-sensitive-unique-sentinel";
    for args in [
        vec!["seed", "--initial-admin-password"],
        vec!["seed", "--initial-admin-password", "short"],
        vec![
            "seed",
            "--initial-admin-password",
            sentinel,
            "--initial-admin-password",
            sentinel,
        ],
        vec![
            "seed",
            "--initial-admin-password",
            sentinel,
            "--platform-admin-user-id",
            "123",
        ],
        vec![
            "seed",
            "--initial-admin-password",
            sentinel,
            "--unknown",
            sentinel,
        ],
        vec!["seed", "--platform-admin-user-id", sentinel],
        vec!["serve", "--initial-admin-password", sentinel],
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_api-server"))
            .args(["--config-dir", "does-not-exist"])
            .args(args)
            .output()
            .unwrap();
        assert!(!output.status.success());
        let combined = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        assert!(!combined.contains(sentinel));
        assert!(!combined.contains("short"));
        assert!(combined.contains("invalid command line arguments"));
        assert!(!combined.contains("configuration"));
    }
    let help = Command::new(env!("CARGO_BIN_EXE_api-server"))
        .args(["seed", "--help"])
        .output()
        .unwrap();
    assert!(help.status.success());
    assert!(String::from_utf8_lossy(&help.stdout).contains("--initial-admin-password <PASSWORD>"));
}

const TEST_JWT_SECRET: &str = "test-cli-jwt-secret-20261228-abcdefghijklmnop";

#[test]
fn help_is_configuration_independent() {
    let result = Command::new(env!("CARGO_BIN_EXE_api-server"))
        .args(["--config-dir", "does-not-exist", "--help"])
        .output()
        .unwrap();
    assert!(result.status.success());
}
#[test]
fn config_check_is_offline_and_redacted() {
    let result = Command::new(env!("CARGO_BIN_EXE_api-server"))
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
        .env(
            "APP_DATABASE__URL",
            "postgres://secret:SECRET_SENTINEL@127.0.0.1:1/offline",
        )
        .env("APP_SNOWFLAKE__WORKER_ID", "7")
        .env("APP_AUTH__JWT_SECRET", TEST_JWT_SECRET)
        .args(["config", "check"])
        .output()
        .unwrap();
    assert!(result.status.success());
    assert!(!String::from_utf8_lossy(&result.stdout).contains("SECRET_SENTINEL"));
    assert!(!String::from_utf8_lossy(&result.stderr).contains("SECRET_SENTINEL"));
    assert!(!String::from_utf8_lossy(&result.stdout).contains(TEST_JWT_SECRET));
    assert!(!String::from_utf8_lossy(&result.stderr).contains(TEST_JWT_SECRET));
}
#[test]
fn short_jwt_secret_fails_config_and_serve_before_network() {
    let sentinel = "short-jwt-secret-sentinel";
    for command in [
        vec!["config", "check"],
        vec!["serve", "--host", "127.0.0.1", "--port", "1"],
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_api-server"))
            .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
            .env("APP_DATABASE__URL", "postgres://unused@127.0.0.1:1/offline")
            .env("APP_SNOWFLAKE__WORKER_ID", "7")
            .env("APP_AUTH__JWT_SECRET", sentinel)
            .args(command)
            .output()
            .unwrap();
        assert!(!output.status.success());
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("auth.jwt_secret"));
        assert!(!stdout.contains(sentinel));
        assert!(!stderr.contains(sentinel));
    }
}
#[test]
fn configuration_failure_is_nonzero() {
    let result = Command::new(env!("CARGO_BIN_EXE_api-server"))
        .args(["--config-dir", "does-not-exist", "config", "check"])
        .output()
        .unwrap();
    assert!(!result.status.success());
}
#[test]
fn seed_requires_explicit_valid_worker_before_network() {
    for worker in [None, Some("1024")] {
        let mut command = Command::new(env!("CARGO_BIN_EXE_api-server"));
        command
            .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
            .env("APP_DATABASE__URL", "postgres://unused@127.0.0.1:1/offline")
            .env_remove("APP_AUTH__JWT_SECRET")
            .env_remove("APP_SNOWFLAKE__WORKER_ID")
            .args(["seed"]);
        if let Some(worker) = worker {
            command.env("APP_SNOWFLAKE__WORKER_ID", worker);
        }
        let output = command.output().unwrap();
        assert!(!output.status.success());
        assert!(
            String::from_utf8_lossy(&output.stderr).contains("snowflake.worker_id"),
            "unexpected stderr: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}
#[test]
fn production_rollback_requires_confirmation_before_connection() {
    let dir = std::env::temp_dir().join(format!("iam-cli-production-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    std::fs::write(dir.join("default.toml"),"[database]\nurl='postgres://unused@127.0.0.1:1/offline'\nssl_mode='verify_full'\n[http]\nhttps_proxy=true\ntrusted_proxies=['127.0.0.1/32']").unwrap();
    std::fs::write(dir.join("production.toml"), "").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_api-server"))
        .args([
            "--config-dir",
            dir.to_str().unwrap(),
            "--env",
            "production",
            "migrate",
            "down",
        ])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("requires --confirm-production")
    );
    std::fs::remove_dir_all(dir).unwrap();
}
