mod common;

use iam_api::{AuditActor, NewUser, UserChanges, UserError, UserFilter, UserStatus};
use iam_database::PgPool;
use iam_http::PageRequest;
use iam_http::{RequestId, SnowflakeGenerator};
use serde_json::Value;
use sqlx::Row;
use std::sync::Arc;

type FailureEventRow = (
    String,
    Option<String>,
    Option<i64>,
    Option<Value>,
    Option<Value>,
);

fn actor(ids: &SnowflakeGenerator) -> AuditActor {
    AuditActor {
        request_id: RequestId::now_v7(),
        actor_id: ids.next_id().unwrap(),
    }
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn user_crud_list_conflicts_and_lock_share_transaction(pool: PgPool) {
    let baseline_users: u64 = sqlx::query_scalar::<_, i64>("SELECT count(*) FROM users")
        .fetch_one(&pool)
        .await
        .unwrap() as u64;
    let ids = Arc::new(SnowflakeGenerator::new(11).unwrap());
    let services = common::services(pool.clone(), ids.clone());
    let users = services.user.clone();
    let alice = users
        .create(
            NewUser {
                username: "  Alice.Admin  ".into(),
                email: " Alice@Example.COM ".into(),
                display_name: Some("  Alice  ".into()),
            },
            actor(&ids),
        )
        .await
        .unwrap();
    assert_eq!(alice.username, "alice.admin");
    assert_eq!(alice.email, "alice@example.com");
    assert_eq!(alice.display_name.as_deref(), Some("Alice"));
    assert_eq!(alice.status, UserStatus::Active);
    assert!(alice.id.get() > 0);

    let audit_text: String = sqlx::query_scalar(
        "SELECT coalesce(before_data::text,'') || ' ' || coalesce(after_data::text,'') \
         FROM audit_events WHERE resource_id=$1 AND action='user.create' AND result='success'",
    )
    .bind(alice.id.get())
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(audit_text.contains("active"));
    assert!(!audit_text.contains("Alice"));
    assert!(!audit_text.contains("alice@example.com"));
    assert!(!audit_text.contains("alice.admin"));

    assert_eq!(users.get(alice.id).await.unwrap(), alice);
    assert!(matches!(
        users.get(ids.next_id().unwrap()).await,
        Err(UserError::NotFound)
    ));

    assert!(matches!(
        users
            .create(
                NewUser {
                    username: " ALICE.ADMIN ".into(),
                    email: "other@example.com".into(),
                    display_name: None,
                },
                actor(&ids),
            )
            .await,
        Err(UserError::UsernameConflict)
    ));
    assert!(matches!(
        users
            .create(
                NewUser {
                    username: "other.user".into(),
                    email: "ALICE@EXAMPLE.COM".into(),
                    display_name: None,
                },
                actor(&ids),
            )
            .await,
        Err(UserError::EmailConflict)
    ));
    let failure: (String, Value, Value) = sqlx::query(
        "SELECT failure_reason, before_data, after_data FROM audit_events \
         WHERE action='user.create' AND result='failure' ORDER BY created_at, id",
    )
    .fetch_all(&pool)
    .await
    .unwrap()
    .into_iter()
    .map(|row| {
        (
            row.get::<Option<String>, _>("failure_reason")
                .unwrap_or_default(),
            row.get::<Option<Value>, _>("before_data")
                .unwrap_or(Value::Null),
            row.get::<Option<Value>, _>("after_data")
                .unwrap_or(Value::Null),
        )
    })
    .last()
    .unwrap();
    assert_eq!(failure.0, "conflict");
    assert_eq!(failure.2["status"], "active");

    let bob = users
        .create(
            NewUser {
                username: "bob".into(),
                email: "bob@example.com".into(),
                display_name: None,
            },
            actor(&ids),
        )
        .await
        .unwrap();
    let carol = users
        .create(
            NewUser {
                username: "carol".into(),
                email: "carol@example.com".into(),
                display_name: Some("Carol".into()),
            },
            actor(&ids),
        )
        .await
        .unwrap();
    let dave_id = ids.next_id().unwrap();
    let erin_id = ids.next_id().unwrap();
    for (id, username) in [(dave_id, "dave"), (erin_id, "erin")] {
        sqlx::query(
            "INSERT INTO users(id,username,email,status,created_at,updated_at) \
             VALUES($1,$2,$3,'active','2026-01-01T00:00:00Z','2026-01-01T00:00:00Z')",
        )
        .bind(id.get())
        .bind(username)
        .bind(format!("{username}@example.com"))
        .execute(&pool)
        .await
        .unwrap();
    }
    let first_page = users
        .list(
            UserFilter::default(),
            PageRequest {
                page: 1,
                page_size: 2,
                sort: Some("created_at".into()),
            },
        )
        .await
        .unwrap();
    assert_eq!(first_page.0.len(), 2);
    assert_eq!(first_page.0[0].id, dave_id);
    assert_eq!(first_page.0[1].id, erin_id);
    assert_eq!(first_page.1.total, baseline_users + 5);
    assert_eq!(first_page.1.total_pages, 3);
    assert!(first_page.1.has_next);

    for page in [
        PageRequest {
            page: 0,
            ..Default::default()
        },
        PageRequest {
            page_size: 101,
            ..Default::default()
        },
        PageRequest {
            sort: Some("id;DROP TABLE users".into()),
            ..Default::default()
        },
    ] {
        assert!(matches!(
            users.list(UserFilter::default(), page).await,
            Err(UserError::Validation(_))
        ));
    }

    let unchanged = users
        .update(alice.id, UserChanges::default(), actor(&ids))
        .await
        .unwrap();
    assert_eq!(unchanged.display_name.as_deref(), Some("Alice"));
    let cleared = users
        .update(
            alice.id,
            UserChanges {
                display_name: Some(None),
                ..Default::default()
            },
            actor(&ids),
        )
        .await
        .unwrap();
    assert!(cleared.display_name.is_none());
    let updated = users
        .update(
            alice.id,
            UserChanges {
                email: Some("  ALICE.NEW@EXAMPLE.COM ".into()),
                display_name: Some(Some(" Alice Updated ".into())),
                status: Some(UserStatus::Disabled),
            },
            actor(&ids),
        )
        .await
        .unwrap();
    assert_eq!(updated.email, "alice.new@example.com");
    assert_eq!(updated.display_name.as_deref(), Some("Alice Updated"));
    assert_eq!(updated.status, UserStatus::Disabled);
    assert!(matches!(
        users
            .update(
                alice.id,
                UserChanges {
                    email: Some("bob@example.com".into()),
                    ..Default::default()
                },
                actor(&ids),
            )
            .await,
        Err(UserError::EmailConflict)
    ));
    assert_eq!(
        users.get(alice.id).await.unwrap().email,
        "alice.new@example.com"
    );
    let disabled = users
        .list(
            UserFilter {
                status: Some(UserStatus::Disabled),
            },
            PageRequest::default(),
        )
        .await
        .unwrap();
    assert_eq!(disabled.0, vec![updated.clone()]);
    let restored = users
        .update(
            alice.id,
            UserChanges {
                status: Some(UserStatus::Active),
                ..Default::default()
            },
            actor(&ids),
        )
        .await
        .unwrap();
    assert_eq!(restored.status, UserStatus::Active);
    assert_eq!(users.get(bob.id).await.unwrap(), bob);
    assert_eq!(users.get(carol.id).await.unwrap(), carol);

    let mut tx = pool.begin().await.unwrap();
    let locked: Option<i64> = sqlx::query_scalar("SELECT id FROM users WHERE id=$1 FOR UPDATE")
        .bind(alice.id.get())
        .fetch_optional(&mut *tx)
        .await
        .unwrap();
    assert_eq!(locked, Some(alice.id.get()));
    sqlx::query("UPDATE users SET display_name='temporary' WHERE id=$1")
        .bind(alice.id.get())
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.rollback().await.unwrap();
    assert_eq!(
        users.get(alice.id).await.unwrap().display_name.as_deref(),
        Some("Alice Updated")
    );
    let mut tx = pool.begin().await.unwrap();
    let missing: Option<i64> = sqlx::query_scalar("SELECT id FROM users WHERE id=$1 FOR UPDATE")
        .bind(ids.next_id().unwrap().get())
        .fetch_optional(&mut *tx)
        .await
        .unwrap();
    assert!(missing.is_none());
    tx.rollback().await.unwrap();

    let payloads: String = sqlx::query_scalar(
        "SELECT coalesce(string_agg(coalesce(before_data::text,'') || coalesce(after_data::text,''),' '),'') \
         FROM audit_events",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(!payloads.contains("alice@example.com"));
    assert!(!payloads.contains("Alice Updated"));
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn audit_failure_rolls_back_user_writes_and_persists_failed_audit(pool: PgPool) {
    let ids = Arc::new(SnowflakeGenerator::new(12).unwrap());
    let services = common::services(pool.clone(), ids.clone());
    let users = services.user.clone();
    let baseline = users
        .create(
            NewUser {
                username: "baseline".into(),
                email: "baseline@example.com".into(),
                display_name: None,
            },
            actor(&ids),
        )
        .await
        .unwrap();
    sqlx::raw_sql(
        r#"
        CREATE FUNCTION fail_user_success_audit() RETURNS trigger LANGUAGE plpgsql AS $$
        BEGIN
            IF NEW.result = 'success' AND NEW.resource_type = 'user' THEN
                RAISE EXCEPTION 'injected audit failure';
            END IF;
            RETURN NEW;
        END;
        $$;
        CREATE TRIGGER fail_user_success_audit_trigger
            BEFORE INSERT ON audit_events
            FOR EACH ROW EXECUTE FUNCTION fail_user_success_audit();
        "#,
    )
    .execute(&pool)
    .await
    .unwrap();

    assert!(matches!(
        users
            .create(
                NewUser {
                    username: "blocked".into(),
                    email: "blocked@example.com".into(),
                    display_name: None,
                },
                actor(&ids),
            )
            .await,
        Err(UserError::Internal)
    ));
    let created: i64 = sqlx::query_scalar("SELECT count(*) FROM users WHERE username='blocked'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(created, 0);

    assert!(matches!(
        users
            .update(
                baseline.id,
                UserChanges {
                    email: Some("changed@example.com".into()),
                    ..Default::default()
                },
                actor(&ids),
            )
            .await,
        Err(UserError::Internal)
    ));
    let stored = users.get(baseline.id).await.unwrap();
    assert_eq!(stored.email, "baseline@example.com");

    let failure_events: Vec<FailureEventRow> = sqlx::query(
        "SELECT action, failure_reason, resource_id, before_data, after_data \
             FROM audit_events WHERE result='failure' ORDER BY created_at, id",
    )
    .fetch_all(&pool)
    .await
    .unwrap()
    .into_iter()
    .map(|row| {
        (
            row.get("action"),
            row.get("failure_reason"),
            row.get("resource_id"),
            row.get("before_data"),
            row.get("after_data"),
        )
    })
    .collect();
    assert_eq!(failure_events.len(), 2);
    assert_eq!(failure_events[0].0, "user.create");
    assert_eq!(failure_events[0].1.as_deref(), Some("internal"));
    assert_eq!(failure_events[0].4.as_ref().unwrap()["status"], "active");
    assert_eq!(failure_events[1].0, "user.update");
    assert_eq!(failure_events[1].1.as_deref(), Some("internal"));
    assert_eq!(failure_events[1].2, Some(baseline.id.get()));
    assert_eq!(failure_events[1].3.as_ref().unwrap()["status"], "active");
    assert_eq!(failure_events[1].4.as_ref().unwrap()["status"], "active");
}
