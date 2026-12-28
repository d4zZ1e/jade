use std::process::Command;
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
        .args(["config", "check"])
        .output()
        .unwrap();
    assert!(result.status.success());
    assert!(!String::from_utf8_lossy(&result.stdout).contains("SECRET_SENTINEL"));
    assert!(!String::from_utf8_lossy(&result.stderr).contains("SECRET_SENTINEL"));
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
fn seed_is_explicit_idempotent_no_business_data() {
    for _ in 0..2 {
        let output = Command::new(env!("CARGO_BIN_EXE_api-server"))
            .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.."))
            .env("APP_DATABASE__URL", "postgres://unused@127.0.0.1:1/offline")
            .args(["seed"])
            .output()
            .unwrap();
        assert!(output.status.success());
        assert_eq!(
            String::from_utf8(output.stdout).unwrap().trim(),
            "no Phase 01 business seed data"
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
