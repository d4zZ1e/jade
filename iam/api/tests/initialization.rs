use iam_api::{AuditService, CredentialService, UserService};
use iam_core::SnowflakeGenerator;
use secrecy::SecretString;
use sqlx::PgPool;
use std::sync::Arc;

const SECRET: &str = "initial-credential-test-sentinel";
fn service(pool: &PgPool, worker: u16) -> CredentialService {
    let ids = Arc::new(SnowflakeGenerator::new(worker).unwrap());
    let audit = AuditService::new(pool.clone());
    CredentialService::new(
        pool.clone(),
        ids.clone(),
        audit.clone(),
        UserService::new(pool.clone(), ids, audit),
    )
}
fn secret(value: &str) -> SecretString {
    SecretString::from(value.to_owned())
}
async fn row(pool: &PgPool) -> String {
    sqlx::query_scalar("SELECT row_to_json(c)::text FROM user_credentials c")
        .fetch_one(pool)
        .await
        .unwrap()
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn initial_credential_is_create_only_and_missing_or_disabled_users_are_rejected(
    pool: PgPool,
) {
    let credentials = service(&pool, 83);
    let (metadata, created) = credentials
        .initialize_initial_admin_password(secret(SECRET))
        .await
        .unwrap();
    assert!(created);
    let before = row(&pool).await;
    assert!(!before.contains(SECRET));
    assert!(before.contains("$argon2id$"));
    assert_eq!(
        credentials
            .verify_password(metadata.user_id, secret(SECRET))
            .await
            .unwrap(),
        Some(true)
    );
    assert_eq!(
        credentials
            .verify_password(metadata.user_id, secret("different-valid-secret"))
            .await
            .unwrap(),
        Some(false)
    );
    let repeat = credentials
        .initialize_initial_admin_password(secret("different-valid-secret"))
        .await
        .unwrap();
    assert_eq!(repeat, (metadata.clone(), false));
    assert!(
        row(&pool).await == before,
        "existing credential must be byte-for-byte unchanged"
    );
    for update in [
        "UPDATE users SET status='disabled' WHERE username='platform.admin'",
        "UPDATE users SET status='active',username='renamed.admin' WHERE username='platform.admin'",
    ] {
        sqlx::query(update).execute(&pool).await.unwrap();
        assert!(
            credentials
                .initialize_initial_admin_password(secret(SECRET))
                .await
                .is_err()
        );
        assert!(row(&pool).await == before);
    }
    let audits: (i64,i64) = sqlx::query_as("SELECT count(*) FILTER (WHERE result='success'),count(*) FILTER (WHERE result='failure') FROM audit_events WHERE action='credential.set' AND actor_type='system' AND actor_id IS NULL")
        .fetch_one(&pool).await.unwrap();
    assert_eq!(audits, (1, 2));
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn concurrent_initialization_creates_once_and_success_audit_fault_rolls_back(pool: PgPool) {
    let a = service(&pool, 84);
    let b = service(&pool, 85);
    let (first, second) = tokio::join!(
        a.initialize_initial_admin_password(secret(SECRET)),
        b.initialize_initial_admin_password(secret("second-initial-secret"))
    );
    let first = first.unwrap();
    let second = second.unwrap();
    assert_ne!(first.1, second.1);
    assert_eq!(first.0, second.0);
    let winner = if first.1 {
        SECRET
    } else {
        "second-initial-secret"
    };
    assert_eq!(
        a.verify_password(first.0.user_id, secret(winner))
            .await
            .unwrap(),
        Some(true)
    );
    let audits: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit_events WHERE action='credential.set' AND result='success'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(audits, 1);
    sqlx::raw_sql("DELETE FROM user_credentials;
        CREATE FUNCTION reject_credential_success() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN
          IF NEW.action='credential.set' AND NEW.result='success' THEN RAISE EXCEPTION 'sensitive-fault-sentinel'; END IF;
          RETURN NEW; END $$;
        CREATE TRIGGER reject_credential_success BEFORE INSERT ON audit_events FOR EACH ROW EXECUTE FUNCTION reject_credential_success();")
        .execute(&pool).await.unwrap();
    let error = a
        .initialize_initial_admin_password(secret(SECRET))
        .await
        .unwrap_err();
    assert!(!format!("{error:?} {error}").contains(SECRET));
    assert!(!format!("{error:?} {error}").contains("sensitive-fault-sentinel"));
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM user_credentials")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
    let failure:i64=sqlx::query_scalar("SELECT count(*) FROM audit_events WHERE action='credential.set' AND result='failure' AND actor_type='system' AND actor_id IS NULL").fetch_one(&pool).await.unwrap();
    assert_eq!(failure, 1);
    sqlx::raw_sql("DROP TRIGGER reject_credential_success ON audit_events; DROP FUNCTION reject_credential_success();").execute(&pool).await.unwrap();
    assert!(
        a.initialize_initial_admin_password(secret(SECRET))
            .await
            .unwrap()
            .1
    );
    let unsafe_audits:i64=sqlx::query_scalar("SELECT count(*) FROM audit_events WHERE after_data::text LIKE '%sentinel%' OR after_data::text LIKE '%$argon2%' OR after_data::text LIKE '%credential_hash%'")
        .fetch_one(&pool).await.unwrap();
    assert_eq!(unsafe_audits, 0);
}
