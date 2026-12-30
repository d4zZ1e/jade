mod common;

use axum::{
    Json,
    body::to_bytes,
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::post,
};
use iam_api::{AuditActor, CredentialError, NewUser};
use iam_database::PgPool;
use iam_http::{DenyAll, RequestId, RoutePolicy, Security, SnowflakeGenerator};
use iam_http::{HttpOptions, PolicyRouter, policy_route, protect};
use secrecy::SecretString;
use serde::Deserialize;
use serde_json::Value;
use sqlx::Row;
use std::{
    io,
    sync::{Arc, Mutex},
};
use tracing_subscriber::fmt::MakeWriter;

fn actor(ids: &SnowflakeGenerator) -> AuditActor {
    AuditActor {
        request_id: RequestId::now_v7(),
        actor_id: ids.next_id().unwrap(),
    }
}

fn secret(value: &str) -> SecretString {
    SecretString::from(value.to_owned())
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn credential_lifecycle_hashing_rotation_revocation_and_missing(pool: PgPool) {
    let ids = Arc::new(SnowflakeGenerator::new(13).unwrap());
    let services = common::services(pool.clone(), ids.clone());
    let users = services.user.clone();
    let credentials = services.credential_commands.clone();
    let user = users
        .create(
            NewUser {
                username: "credential.user".into(),
                email: "credential.user@example.com".into(),
                display_name: None,
            },
            actor(&ids),
        )
        .await
        .unwrap();
    let password = "valid-passphrase-2026-abc";
    assert!(matches!(
        credentials.get_password_metadata(user.id).await,
        Err(CredentialError::NotFound)
    ));
    let (created, is_new) = credentials
        .set_password(user.id, secret(password), actor(&ids))
        .await
        .unwrap();
    assert!(is_new);
    assert_eq!(created.user_id, user.id);
    assert_eq!(created.credential_type, iam_api::CredentialType::Password);
    assert!(created.id.get() > 0);
    let hash1: String =
        sqlx::query_scalar("SELECT credential_hash FROM user_credentials WHERE id=$1")
            .bind(created.id.get())
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(hash1.starts_with("$argon2id$"));
    assert!(hash1.contains("$v=19$"));
    assert_ne!(hash1, password);
    assert_eq!(
        credentials
            .verify_password(user.id, secret(password))
            .await
            .unwrap(),
        Some(true)
    );
    assert_eq!(
        credentials
            .verify_password(user.id, secret("Wrong Horse Battery Staple"))
            .await
            .unwrap(),
        Some(false)
    );
    assert_eq!(
        credentials
            .verify_password(ids.next_id().unwrap(), secret(password))
            .await
            .unwrap(),
        None
    );

    let (rotated, is_new) = credentials
        .set_password(user.id, secret(password), actor(&ids))
        .await
        .unwrap();
    assert!(!is_new);
    assert_eq!(rotated.id, created.id);
    assert_eq!(rotated.created_at, created.created_at);
    assert!(rotated.updated_at >= created.updated_at);
    let hash2: String =
        sqlx::query_scalar("SELECT credential_hash FROM user_credentials WHERE id=$1")
            .bind(created.id.get())
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(hash2.starts_with("$argon2id$"));
    assert_ne!(hash1, hash2);
    assert_eq!(
        credentials.get_password_metadata(user.id).await.unwrap(),
        rotated
    );

    credentials
        .revoke_password(user.id, actor(&ids))
        .await
        .unwrap();
    assert!(matches!(
        credentials.get_password_metadata(user.id).await,
        Err(CredentialError::NotFound)
    ));
    assert_eq!(
        credentials
            .verify_password(user.id, secret(password))
            .await
            .unwrap(),
        None
    );
    assert!(matches!(
        credentials.revoke_password(user.id, actor(&ids)).await,
        Err(CredentialError::NotFound)
    ));
    let missing = ids.next_id().unwrap();
    assert!(matches!(
        credentials
            .set_password(missing, secret(password), actor(&ids))
            .await,
        Err(CredentialError::NotFound)
    ));
    assert!(matches!(
        credentials.revoke_password(missing, actor(&ids)).await,
        Err(CredentialError::NotFound)
    ));

    let actions: Vec<(String, Value)> = sqlx::query(
        "SELECT action, after_data FROM audit_events \
         WHERE resource_type='credential' AND resource_id=$1 AND result='success' \
         ORDER BY created_at, id",
    )
    .bind(created.id.get())
    .fetch_all(&pool)
    .await
    .unwrap()
    .into_iter()
    .map(|row| {
        (
            row.get("action"),
            row.get::<Option<Value>, _>("after_data").unwrap(),
        )
    })
    .collect();
    assert_eq!(actions.len(), 3);
    assert_eq!(actions[0].0, "credential.set");
    assert_eq!(actions[0].1["status"], "created");
    assert_eq!(actions[0].1["code"], user.id.to_string());
    assert_eq!(actions[1].1["status"], "rotated");
    assert_eq!(actions[2].0, "credential.revoke");
    assert!(actions.iter().all(|(_, data)| {
        let text = data.to_string();
        !text.contains(password) && !text.contains("$argon2id$")
    }));
    let metadata = serde_json::to_value(rotated).unwrap();
    assert_eq!(metadata.as_object().unwrap().len(), 5);
    assert!(!metadata.to_string().contains(password));
    assert!(!metadata.to_string().contains("$argon2id$"));
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn concurrent_set_serializes_and_audit_failure_rolls_back(pool: PgPool) {
    let ids = Arc::new(SnowflakeGenerator::new(14).unwrap());
    let services = common::services(pool.clone(), ids.clone());
    let users = services.user.clone();
    let credentials = services.credential_commands.clone();
    let first_user = users
        .create(
            NewUser {
                username: "concurrent.one".into(),
                email: "concurrent.one@example.com".into(),
                display_name: None,
            },
            actor(&ids),
        )
        .await
        .unwrap();
    let second_user = users
        .create(
            NewUser {
                username: "concurrent.two".into(),
                email: "concurrent.two@example.com".into(),
                display_name: None,
            },
            actor(&ids),
        )
        .await
        .unwrap();

    let password_one = "Concurrent Password One";
    let password_two = "Concurrent Password Two";
    let actor_one = actor(&ids);
    let actor_two = actor(&ids);
    let (one, two) = tokio::join!(
        credentials.set_password(first_user.id, secret(password_one), actor_one,),
        credentials.set_password(first_user.id, secret(password_two), actor_two,),
    );
    let (one, two) = (one.unwrap(), two.unwrap());
    assert_eq!(one.0.id, two.0.id);
    assert_ne!(one.1, two.1);
    let final_metadata = credentials
        .get_password_metadata(first_user.id)
        .await
        .unwrap();
    assert!(
        final_metadata.updated_at == one.0.updated_at
            || final_metadata.updated_at == two.0.updated_at
    );
    let row_count: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM user_credentials WHERE user_id=$1 AND credential_type='password'",
    )
    .bind(first_user.id.get())
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(row_count, 1);
    let verified = vec![
        credentials
            .verify_password(first_user.id, secret(password_one))
            .await
            .unwrap(),
        credentials
            .verify_password(first_user.id, secret(password_two))
            .await
            .unwrap(),
    ];
    assert_eq!(
        verified
            .into_iter()
            .filter(|value| *value == Some(true))
            .count(),
        1
    );
    let success_audits: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit_events \
         WHERE resource_type='credential' AND resource_id=$1 AND action='credential.set' AND result='success'",
    )
    .bind(final_metadata.id.get())
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(success_audits, 2);

    let hash_before: String =
        sqlx::query_scalar("SELECT credential_hash FROM user_credentials WHERE id=$1")
            .bind(final_metadata.id.get())
            .fetch_one(&pool)
            .await
            .unwrap();
    sqlx::raw_sql(
        r#"
        CREATE FUNCTION fail_credential_success_audit() RETURNS trigger LANGUAGE plpgsql AS $$
        BEGIN
            IF NEW.result = 'success' AND NEW.action = 'credential.set' THEN
                RAISE EXCEPTION 'injected credential audit failure';
            END IF;
            RETURN NEW;
        END;
        $$;
        CREATE TRIGGER fail_credential_success_audit_trigger
            BEFORE INSERT ON audit_events
            FOR EACH ROW EXECUTE FUNCTION fail_credential_success_audit();
        "#,
    )
    .execute(&pool)
    .await
    .unwrap();

    let rotation_password = "Rotation Must Roll Back";
    assert!(matches!(
        credentials
            .set_password(first_user.id, secret(rotation_password), actor(&ids),)
            .await,
        Err(CredentialError::Internal)
    ));
    let hash_after: String =
        sqlx::query_scalar("SELECT credential_hash FROM user_credentials WHERE id=$1")
            .bind(final_metadata.id.get())
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(hash_after, hash_before);
    assert_eq!(
        credentials
            .verify_password(first_user.id, secret(rotation_password))
            .await
            .unwrap(),
        Some(false)
    );

    let failed_create_password = "Create Must Roll Back";
    assert!(matches!(
        credentials
            .set_password(second_user.id, secret(failed_create_password), actor(&ids),)
            .await,
        Err(CredentialError::Internal)
    ));
    let second_count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM user_credentials WHERE user_id=$1")
            .bind(second_user.id.get())
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(second_count, 0);

    let failures: Vec<(Option<i64>, String, Value)> = sqlx::query(
        "SELECT resource_id, failure_reason, after_data FROM audit_events \
         WHERE action='credential.set' AND result='failure' ORDER BY created_at, id",
    )
    .fetch_all(&pool)
    .await
    .unwrap()
    .into_iter()
    .map(|row| {
        (
            row.get("resource_id"),
            row.get::<Option<String>, _>("failure_reason").unwrap(),
            row.get::<Option<Value>, _>("after_data").unwrap(),
        )
    })
    .collect();
    assert_eq!(failures.len(), 2);
    let rotation_failure = failures
        .iter()
        .find(|(_, _, data)| data["code"] == first_user.id.to_string())
        .unwrap();
    assert_eq!(rotation_failure.0, Some(final_metadata.id.get()));
    assert_eq!(rotation_failure.1, "internal");
    assert_eq!(rotation_failure.2["status"], "failed");
    let create_failure = failures
        .iter()
        .find(|(_, _, data)| data["code"] == second_user.id.to_string())
        .unwrap();
    assert!(create_failure.0.is_some());
    assert_ne!(create_failure.0, Some(final_metadata.id.get()));
    assert_eq!(create_failure.1, "internal");
    assert_eq!(create_failure.2["status"], "failed");

    let leaked: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit_events \
         WHERE coalesce(before_data::text,'') LIKE '%'||$1||'%' \
            OR coalesce(after_data::text,'') LIKE '%'||$1||'%' \
            OR coalesce(before_data::text,'') LIKE '%'||$2||'%' \
            OR coalesce(after_data::text,'') LIKE '%'||$2||'%' \
            OR coalesce(before_data::text,'') || coalesce(after_data::text,'') LIKE '%$argon2id$%'",
    )
    .bind(rotation_password)
    .bind(failed_create_password)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(leaked, 0);
}

#[derive(Deserialize)]
struct SecretBody {
    password: SecretString,
}

async fn panic_with_secret(Json(body): Json<SecretBody>) -> Response {
    let _secret = body.password;
    panic!("credential panic path");
}

#[derive(Clone)]
struct Capture(Arc<Mutex<Vec<u8>>>);

impl<'a> MakeWriter<'a> for Capture {
    type Writer = Capture;

    fn make_writer(&'a self) -> Self::Writer {
        self.clone()
    }
}

impl io::Write for Capture {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buffer);
        Ok(buffer.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn unique_sensitive_sentinel_never_escapes_success_invalid_conflict_or_panic(pool: PgPool) {
    let ids = Arc::new(SnowflakeGenerator::new(15).unwrap());
    let services = common::services(pool.clone(), ids.clone());
    let users = services.user.clone();
    let credentials = services.credential_commands.clone();
    let sentinel = "UNIQUE-CREDENTIAL-SENTINEL-77F2";
    let invalid_sentinel = &sentinel[..11];
    let success_user = users
        .create(
            NewUser {
                username: "sentinel.success".into(),
                email: "sentinel.success@example.com".into(),
                display_name: None,
            },
            actor(&ids),
        )
        .await
        .unwrap();
    let invalid_user = users
        .create(
            NewUser {
                username: "sentinel.invalid".into(),
                email: "sentinel.invalid@example.com".into(),
                display_name: None,
            },
            actor(&ids),
        )
        .await
        .unwrap();
    let conflict_user = users
        .create(
            NewUser {
                username: "sentinel.conflict".into(),
                email: "sentinel.conflict@example.com".into(),
                display_name: None,
            },
            actor(&ids),
        )
        .await
        .unwrap();

    let (metadata, _) = credentials
        .set_password(success_user.id, secret(sentinel), actor(&ids))
        .await
        .unwrap();
    let metadata_text = serde_json::to_value(&metadata).unwrap().to_string();
    assert!(!metadata_text.contains(sentinel));
    let stored_hash: String =
        sqlx::query_scalar("SELECT credential_hash FROM user_credentials WHERE id=$1")
            .bind(metadata.id.get())
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(stored_hash.starts_with("$argon2id$"));
    assert!(!stored_hash.contains(sentinel));

    let invalid_error = credentials
        .set_password(invalid_user.id, secret(invalid_sentinel), actor(&ids))
        .await
        .unwrap_err();
    assert!(matches!(invalid_error, CredentialError::Validation(_)));
    let invalid_response =
        iam_http::finalize_error_response(invalid_error.into_response(), RequestId::now_v7()).await;
    assert_eq!(invalid_response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let invalid_body = to_bytes(invalid_response.into_body(), 65536).await.unwrap();
    let invalid_json: Value = serde_json::from_slice(&invalid_body).unwrap();
    assert_eq!(invalid_json["code"], "CREDENTIAL.VALIDATION_FAILED");
    assert!(invalid_json.get("errors").is_none());
    assert!(!String::from_utf8_lossy(&invalid_body).contains(invalid_sentinel));

    sqlx::raw_sql(
        r#"
        CREATE FUNCTION reject_credential_conflict() RETURNS trigger LANGUAGE plpgsql AS $$
        BEGIN
            RAISE EXCEPTION USING
                ERRCODE = '23505',
                MESSAGE = 'injected credential conflict',
                CONSTRAINT = 'user_credentials_user_type_key';
        END;
        $$;
        CREATE TRIGGER reject_credential_conflict_trigger
            BEFORE INSERT ON user_credentials
            FOR EACH ROW EXECUTE FUNCTION reject_credential_conflict();
        "#,
    )
    .execute(&pool)
    .await
    .unwrap();
    let conflict_error = credentials
        .set_password(conflict_user.id, secret(sentinel), actor(&ids))
        .await
        .unwrap_err();
    assert!(matches!(conflict_error, CredentialError::Internal));
    let conflict_response =
        iam_http::finalize_error_response(conflict_error.into_response(), RequestId::now_v7())
            .await;
    let conflict_body = to_bytes(conflict_response.into_body(), 65536)
        .await
        .unwrap();
    let conflict_json: Value = serde_json::from_slice(&conflict_body).unwrap();
    assert_eq!(conflict_json["code"], "COMMON.INTERNAL_ERROR");
    assert!(!String::from_utf8_lossy(&conflict_body).contains(sentinel));

    let capture = Capture(Arc::new(Mutex::new(Vec::new())));
    let subscriber = tracing_subscriber::fmt()
        .with_env_filter("trace")
        .with_writer(capture.clone())
        .with_ansi(false)
        .finish();
    let _guard = tracing::subscriber::set_default(subscriber);
    let security = Arc::new(Security::new(DenyAll));
    let panic_router = protect(
        PolicyRouter::new().route(
            "/panic",
            policy_route(post(panic_with_secret), security, RoutePolicy::Public, ""),
        ),
        HttpOptions::default(),
    )
    .unwrap();
    let mut panic_body = serde_json::Map::new();
    panic_body.insert("password".into(), Value::String(sentinel.to_owned()));
    let panic_response = common::request(
        &panic_router,
        axum::http::Method::POST,
        "/panic",
        None,
        Some(Value::Object(panic_body)),
        &[],
    )
    .await;
    assert_eq!(panic_response.status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(panic_response.json()["code"], "COMMON.INTERNAL_ERROR");
    assert!(!panic_response.text().contains(sentinel));
    let captured_logs = String::from_utf8(capture.0.lock().unwrap().clone()).unwrap();
    assert!(captured_logs.contains("http.access"));
    assert!(!captured_logs.contains(sentinel));

    let panic_payload = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
        let _held = secret(sentinel);
        panic!("credential panic payload");
    }))
    .unwrap_err();
    let message = if let Some(message) = panic_payload.downcast_ref::<&str>() {
        (*message).to_owned()
    } else if let Some(message) = panic_payload.downcast_ref::<String>() {
        message.clone()
    } else {
        String::new()
    };
    assert!(!message.contains(sentinel));

    let database_leaks: i64 = sqlx::query_scalar(
        "SELECT
            (SELECT count(*) FROM users
             WHERE username LIKE '%'||$1||'%'
                OR email LIKE '%'||$1||'%'
                OR coalesce(display_name,'') LIKE '%'||$1||'%')
          + (SELECT count(*) FROM user_credentials
             WHERE credential_hash LIKE '%'||$1||'%'
                OR credential_hash LIKE '%'||$2||'%')
          + (SELECT count(*) FROM audit_events
             WHERE coalesce(before_data::text,'') LIKE '%'||$1||'%'
                OR coalesce(after_data::text,'') LIKE '%'||$1||'%'
                OR coalesce(before_data::text,'') LIKE '%'||$2||'%'
                OR coalesce(after_data::text,'') LIKE '%'||$2||'%'
                OR coalesce(before_data::text,'') || coalesce(after_data::text,'') LIKE '%$argon2id$%')",
    )
    .bind(sentinel)
    .bind(invalid_sentinel)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(database_leaks, 0);

    let invalid_failed: (String, Value) = sqlx::query(
        "SELECT failure_reason, after_data FROM audit_events \
         WHERE action='credential.set' AND result='failure' AND after_data->>'code'=$1",
    )
    .bind(invalid_user.id.to_string())
    .fetch_one(&pool)
    .await
    .map(|row| {
        (
            row.get::<Option<String>, _>("failure_reason").unwrap(),
            row.get::<Option<Value>, _>("after_data").unwrap(),
        )
    })
    .unwrap();
    assert_eq!(invalid_failed.0, "validation");
    assert_eq!(invalid_failed.1["status"], "validation_failed");
    assert!(!invalid_failed.1.to_string().contains(invalid_sentinel));
    let conflict_count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM user_credentials WHERE user_id=$1")
            .bind(conflict_user.id.get())
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(conflict_count, 0);
    let conflict_failed: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit_events \
         WHERE action='credential.set' AND result='failure' AND after_data->>'code'=$1",
    )
    .bind(conflict_user.id.to_string())
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(conflict_failed, 1);
}
