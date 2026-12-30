mod common;

use axum::http::{Method, StatusCode, header};
use common::{
    PLATFORM_TOKEN, TENANT_TOKEN, TestResponse, platform_harness, request, tenant_harness,
    tenant_member_harness,
};
use iam_api::{
    AuditActor, MemberChanges, MemberError, MemberFilter, MemberStatus, NewMember, NewTenant,
    NewUser, TenantChanges, TenantStatus, UserChanges, UserStatus,
};
use iam_database::PgPool;
use iam_http::{HttpOptions, PageRequest};
use iam_http::{RequestId, SnowflakeGenerator, SnowflakeId};
use secrecy::SecretString;
use serde_json::{Value, json};
use sqlx::Row;
use std::sync::Arc;

fn actor(ids: &SnowflakeGenerator) -> AuditActor {
    AuditActor {
        request_id: RequestId::now_v7(),
        actor_id: ids.next_id().unwrap(),
    }
}

fn status_only(value: &Value) -> bool {
    value
        .as_object()
        .is_some_and(|object| object.len() == 1 && object.get("status").is_some())
}

fn assert_error(response: &TestResponse, status: StatusCode, code: &str) -> Value {
    assert_eq!(response.status, status);
    assert_eq!(
        response.headers.get(header::CONTENT_TYPE).unwrap(),
        "application/json"
    );
    let body = response.json();
    assert_eq!(body["code"], code);
    let request_id = body["request_id"].as_str().unwrap();
    assert_eq!(
        request_id
            .parse::<RequestId>()
            .unwrap()
            .as_uuid()
            .get_version_num(),
        7
    );
    assert_eq!(
        response
            .headers
            .get("x-request-id")
            .unwrap()
            .to_str()
            .unwrap(),
        request_id
    );
    body
}

async fn create_tenant(
    services: &iam_api::Services,
    ids: &SnowflakeGenerator,
    code: &str,
) -> iam_api::Tenant {
    services
        .tenant
        .create(
            NewTenant {
                code: code.into(),
                name: code.into(),
            },
            actor(ids),
        )
        .await
        .unwrap()
}

async fn create_user(
    services: &iam_api::Services,
    ids: &SnowflakeGenerator,
    username: &str,
) -> iam_api::User {
    services
        .user
        .create(
            NewUser {
                username: username.into(),
                email: format!("{username}@example.com"),
                display_name: None,
            },
            actor(ids),
        )
        .await
        .unwrap()
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn member_lifecycle_uniqueness_transitions_scope_and_pagination(pool: PgPool) {
    let ids = Arc::new(SnowflakeGenerator::new(31).unwrap());
    let services = common::services(pool.clone(), ids.clone());
    let tenant_a = create_tenant(&services, &ids, "tenant-a").await;
    let tenant_b = create_tenant(&services, &ids, "tenant-b").await;
    let alice = create_user(&services, &ids, "alice").await;
    let bob = create_user(&services, &ids, "bob").await;
    let carol = create_user(&services, &ids, "carol").await;
    let dave = create_user(&services, &ids, "dave").await;
    let members = services.member_commands.clone();

    let alice_member = members
        .add_for_platform(tenant_a.id, NewMember { user_id: alice.id }, actor(&ids))
        .await
        .unwrap();
    assert_eq!(alice_member.tenant_id, tenant_a.id);
    assert_eq!(alice_member.user_id, alice.id);
    assert_eq!(alice_member.status, MemberStatus::Active);
    assert!(alice_member.id.get() > 0);

    let audit = sqlx::query(
        "SELECT tenant_id, actor_type, action, before_data, after_data \
         FROM audit_events WHERE resource_id=$1 AND action='member.create' AND result='success'",
    )
    .bind(alice_member.id.get())
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        audit.get::<Option<i64>, _>("tenant_id"),
        Some(tenant_a.id.get())
    );
    assert_eq!(audit.get::<String, _>("actor_type"), "platform");
    assert_eq!(audit.get::<String, _>("action"), "member.create");
    assert!(audit.get::<Option<Value>, _>("before_data").is_none());
    assert!(status_only(
        &audit.get::<Option<Value>, _>("after_data").unwrap()
    ));

    assert_eq!(
        members
            .get_for_platform(tenant_a.id, alice_member.id)
            .await
            .unwrap(),
        alice_member
    );
    assert!(matches!(
        members.get_for_platform(tenant_b.id, alice_member.id).await,
        Err(MemberError::NotFound)
    ));
    let scoped_b = members
        .list_for_platform(tenant_b.id, MemberFilter::default(), PageRequest::default())
        .await
        .unwrap();
    assert!(scoped_b.0.is_empty());
    assert_eq!(scoped_b.1.total, 0);

    assert!(matches!(
        members
            .add_for_platform(tenant_a.id, NewMember { user_id: alice.id }, actor(&ids),)
            .await,
        Err(MemberError::AlreadyExists)
    ));
    assert!(matches!(
        members
            .add_for_platform(
                ids.next_id().unwrap(),
                NewMember { user_id: alice.id },
                actor(&ids),
            )
            .await,
        Err(MemberError::TenantNotFound)
    ));
    let missing_user = ids.next_id().unwrap();
    assert!(matches!(
        members
            .add_for_platform(
                tenant_a.id,
                NewMember {
                    user_id: missing_user
                },
                actor(&ids),
            )
            .await,
        Err(MemberError::UserNotFound)
    ));
    let count_for_pair: i64 =
        sqlx::query_scalar("SELECT count(*) FROM tenant_members WHERE tenant_id=$1 AND user_id=$2")
            .bind(tenant_a.id.get())
            .bind(alice.id.get())
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(count_for_pair, 1);
    let missing_user_count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM tenant_members WHERE user_id=$1")
            .bind(missing_user.get())
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(missing_user_count, 0);

    let invalid_status_id = ids.next_id().unwrap();
    let invalid_status = sqlx::query(
        "INSERT INTO tenant_members(id,tenant_id,user_id,status,created_at,updated_at) \
         VALUES($1,$2,$3,'paused',NOW(),NOW())",
    )
    .bind(invalid_status_id.get())
    .bind(tenant_a.id.get())
    .bind(bob.id.get())
    .execute(&pool)
    .await;
    assert!(invalid_status.is_err());
    let duplicate = sqlx::query(
        "INSERT INTO tenant_members(id,tenant_id,user_id,status,created_at,updated_at) \
         VALUES($1,$2,$3,'active',NOW(),NOW())",
    )
    .bind(ids.next_id().unwrap().get())
    .bind(tenant_a.id.get())
    .bind(alice.id.get())
    .execute(&pool)
    .await;
    assert!(duplicate.is_err());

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
            sort: Some("user_id".into()),
            ..Default::default()
        },
    ] {
        assert!(matches!(
            members
                .list_for_platform(tenant_a.id, MemberFilter::default(), page)
                .await,
            Err(MemberError::Validation(_))
        ));
    }

    let success_count_before: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit_events \
         WHERE action IN ('member.create','member.update','member.restore') \
           AND result='success'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let unchanged = members
        .update_for_platform(
            tenant_a.id,
            alice_member.id,
            MemberChanges::default(),
            actor(&ids),
        )
        .await
        .unwrap();
    assert_eq!(unchanged.updated_at, alice_member.updated_at);
    let same = members
        .update_for_platform(
            tenant_a.id,
            alice_member.id,
            MemberChanges {
                status: Some(MemberStatus::Active),
            },
            actor(&ids),
        )
        .await
        .unwrap();
    assert_eq!(same.status, MemberStatus::Active);
    assert_eq!(same.updated_at, alice_member.updated_at);
    let success_count_after: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit_events \
         WHERE action IN ('member.create','member.update','member.restore') \
           AND result='success'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(success_count_after, success_count_before);

    let disabled = members
        .update_for_platform(
            tenant_a.id,
            alice_member.id,
            MemberChanges {
                status: Some(MemberStatus::Disabled),
            },
            actor(&ids),
        )
        .await
        .unwrap();
    assert_eq!(disabled.status, MemberStatus::Disabled);
    assert_eq!(disabled.created_at, alice_member.created_at);
    assert_eq!(
        members
            .list_for_platform(
                tenant_a.id,
                MemberFilter {
                    status: Some(MemberStatus::Disabled),
                },
                PageRequest::default(),
            )
            .await
            .unwrap()
            .0,
        vec![disabled.clone()]
    );
    assert!(matches!(
        members
            .restore_for_platform(tenant_a.id, disabled.id, actor(&ids))
            .await,
        Err(MemberError::InvalidTransition)
    ));
    let active_again = members
        .update_for_platform(
            tenant_a.id,
            disabled.id,
            MemberChanges {
                status: Some(MemberStatus::Active),
            },
            actor(&ids),
        )
        .await
        .unwrap();
    assert_eq!(active_again.status, MemberStatus::Active);
    assert!(matches!(
        members
            .restore_for_platform(tenant_a.id, active_again.id, actor(&ids))
            .await,
        Err(MemberError::InvalidTransition)
    ));
    let removed = members
        .update_for_platform(
            tenant_a.id,
            active_again.id,
            MemberChanges {
                status: Some(MemberStatus::Removed),
            },
            actor(&ids),
        )
        .await
        .unwrap();
    assert_eq!(removed.status, MemberStatus::Removed);
    let same_removed = members
        .update_for_platform(
            tenant_a.id,
            removed.id,
            MemberChanges {
                status: Some(MemberStatus::Removed),
            },
            actor(&ids),
        )
        .await
        .unwrap();
    assert_eq!(same_removed.updated_at, removed.updated_at);
    for target in [MemberStatus::Active, MemberStatus::Disabled] {
        assert!(matches!(
            members
                .update_for_platform(
                    tenant_a.id,
                    removed.id,
                    MemberChanges {
                        status: Some(target),
                    },
                    actor(&ids),
                )
                .await,
            Err(MemberError::InvalidTransition)
        ));
    }
    assert!(matches!(
        members
            .add_for_platform(tenant_a.id, NewMember { user_id: alice.id }, actor(&ids),)
            .await,
        Err(MemberError::AlreadyExists)
    ));
    assert_eq!(
        members
            .get_for_platform(tenant_a.id, removed.id)
            .await
            .unwrap()
            .status,
        MemberStatus::Removed
    );
    assert!(matches!(
        members.get_for_platform(tenant_b.id, removed.id).await,
        Err(MemberError::NotFound)
    ));
    assert!(matches!(
        members
            .update_for_platform(
                tenant_b.id,
                removed.id,
                MemberChanges {
                    status: Some(MemberStatus::Active),
                },
                actor(&ids),
            )
            .await,
        Err(MemberError::NotFound)
    ));
    assert!(matches!(
        members
            .restore_for_platform(tenant_b.id, removed.id, actor(&ids))
            .await,
        Err(MemberError::NotFound)
    ));

    let restored = members
        .restore_for_platform(tenant_a.id, removed.id, actor(&ids))
        .await
        .unwrap();
    assert_eq!(restored.id, removed.id);
    assert_eq!(restored.tenant_id, removed.tenant_id);
    assert_eq!(restored.user_id, removed.user_id);
    assert_eq!(restored.created_at, removed.created_at);
    assert_eq!(restored.status, MemberStatus::Active);
    assert!(restored.updated_at >= removed.updated_at);

    let failed_transitions: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit_events \
         WHERE resource_type='member' AND result='failure' \
           AND failure_reason='conflict'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(failed_transitions >= 5);
    let payload_rows = sqlx::query(
        "SELECT before_data, after_data FROM audit_events \
         WHERE resource_type='member' AND result='success'",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    for row in &payload_rows {
        if let Some(before) = row.get::<Option<Value>, _>("before_data") {
            assert!(status_only(&before));
        }
        if let Some(after) = row.get::<Option<Value>, _>("after_data") {
            assert!(status_only(&after));
        }
    }

    let bob_member = members
        .add_for_platform(tenant_a.id, NewMember { user_id: bob.id }, actor(&ids))
        .await
        .unwrap();
    let carol_member = members
        .add_for_platform(tenant_a.id, NewMember { user_id: carol.id }, actor(&ids))
        .await
        .unwrap();
    let dave_member = members
        .add_for_platform(tenant_a.id, NewMember { user_id: dave.id }, actor(&ids))
        .await
        .unwrap();
    members
        .add_for_platform(tenant_b.id, NewMember { user_id: bob.id }, actor(&ids))
        .await
        .unwrap();
    sqlx::query(
        "UPDATE tenant_members SET created_at='2026-01-01T00:00:00Z' \
         WHERE tenant_id=$1",
    )
    .bind(tenant_a.id.get())
    .execute(&pool)
    .await
    .unwrap();
    let first_page = members
        .list_for_platform(
            tenant_a.id,
            MemberFilter::default(),
            PageRequest {
                page: 1,
                page_size: 2,
                sort: Some("created_at".into()),
            },
        )
        .await
        .unwrap();
    assert_eq!(
        first_page
            .0
            .iter()
            .map(|member| member.id)
            .collect::<Vec<_>>(),
        vec![restored.id, bob_member.id]
    );
    assert_eq!(first_page.1.total, 4);
    assert_eq!(first_page.1.total_pages, 2);
    assert!(first_page.1.has_next);
    let second_page = members
        .list_for_platform(
            tenant_a.id,
            MemberFilter::default(),
            PageRequest {
                page: 2,
                page_size: 2,
                sort: Some("created_at".into()),
            },
        )
        .await
        .unwrap();
    assert_eq!(
        second_page
            .0
            .iter()
            .map(|member| member.id)
            .collect::<Vec<_>>(),
        vec![carol_member.id, dave_member.id]
    );
    assert!(!second_page.1.has_next);
    assert_eq!(
        members
            .list_for_platform(tenant_b.id, MemberFilter::default(), PageRequest::default(),)
            .await
            .unwrap()
            .1
            .total,
        1
    );
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn member_audit_failure_rolls_back_and_persists_failure_events(pool: PgPool) {
    let ids = Arc::new(SnowflakeGenerator::new(32).unwrap());
    let services = common::services(pool.clone(), ids.clone());
    let tenant = create_tenant(&services, &ids, "audit-tenant").await;
    let baseline_user = create_user(&services, &ids, "baseline.member").await;
    let removed_user = create_user(&services, &ids, "removed.member").await;
    let blocked_user = create_user(&services, &ids, "blocked.member").await;
    let members = services.member_commands.clone();
    let baseline = members
        .add_for_platform(
            tenant.id,
            NewMember {
                user_id: baseline_user.id,
            },
            actor(&ids),
        )
        .await
        .unwrap();
    let removed = members
        .add_for_platform(
            tenant.id,
            NewMember {
                user_id: removed_user.id,
            },
            actor(&ids),
        )
        .await
        .unwrap();
    let removed = members
        .update_for_platform(
            tenant.id,
            removed.id,
            MemberChanges {
                status: Some(MemberStatus::Removed),
            },
            actor(&ids),
        )
        .await
        .unwrap();
    sqlx::raw_sql(
        r#"
        CREATE FUNCTION fail_member_success_audit() RETURNS trigger LANGUAGE plpgsql AS $$
        BEGIN
            IF NEW.result = 'success' AND NEW.resource_type = 'member' THEN
                RAISE EXCEPTION 'injected member audit failure';
            END IF;
            RETURN NEW;
        END;
        $$;
        CREATE TRIGGER fail_member_success_audit_trigger
            BEFORE INSERT ON audit_events
            FOR EACH ROW EXECUTE FUNCTION fail_member_success_audit();
        "#,
    )
    .execute(&pool)
    .await
    .unwrap();

    assert!(matches!(
        members
            .add_for_platform(
                tenant.id,
                NewMember {
                    user_id: blocked_user.id
                },
                actor(&ids),
            )
            .await,
        Err(MemberError::Internal)
    ));
    let blocked_count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM tenant_members WHERE user_id=$1")
            .bind(blocked_user.id.get())
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(blocked_count, 0);

    assert!(matches!(
        members
            .update_for_platform(
                tenant.id,
                baseline.id,
                MemberChanges {
                    status: Some(MemberStatus::Disabled),
                },
                actor(&ids),
            )
            .await,
        Err(MemberError::Internal)
    ));
    assert_eq!(
        members
            .get_for_platform(tenant.id, baseline.id)
            .await
            .unwrap()
            .status,
        MemberStatus::Active
    );
    assert!(matches!(
        members
            .restore_for_platform(tenant.id, removed.id, actor(&ids))
            .await,
        Err(MemberError::Internal)
    ));
    assert_eq!(
        members
            .get_for_platform(tenant.id, removed.id)
            .await
            .unwrap()
            .status,
        MemberStatus::Removed
    );

    let failure_rows = sqlx::query(
        "SELECT action, failure_reason, tenant_id, before_data, after_data \
         FROM audit_events WHERE resource_type='member' AND result='failure' \
         ORDER BY action",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(failure_rows.len(), 3);
    let actions: Vec<String> = failure_rows
        .iter()
        .map(|row| row.get::<String, _>("action"))
        .collect();
    assert_eq!(
        actions,
        vec!["member.create", "member.restore", "member.update"]
    );
    for row in failure_rows {
        assert_eq!(
            row.get::<Option<String>, _>("failure_reason").as_deref(),
            Some("internal")
        );
        assert_eq!(
            row.get::<Option<i64>, _>("tenant_id"),
            Some(tenant.id.get())
        );
        for column in ["before_data", "after_data"] {
            if let Some(value) = row.get::<Option<Value>, _>(column) {
                assert!(status_only(&value));
            }
        }
    }
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn concurrent_member_create_and_restore_are_serialized(pool: PgPool) {
    let ids = Arc::new(SnowflakeGenerator::new(33).unwrap());
    let services = common::services(pool.clone(), ids.clone());
    let tenant = create_tenant(&services, &ids, "concurrency").await;
    let user = create_user(&services, &ids, "concurrent.user").await;
    let members = services.member_commands.clone();
    let first = actor(&ids);
    let second = actor(&ids);
    let (one, two) = tokio::join!(
        members.add_for_platform(tenant.id, NewMember { user_id: user.id }, first,),
        members.add_for_platform(tenant.id, NewMember { user_id: user.id }, second,),
    );
    let created = match (one, two) {
        (Ok(member), Err(MemberError::AlreadyExists))
        | (Err(MemberError::AlreadyExists), Ok(member)) => member,
        other => panic!("expected one create and one conflict, got {other:?}"),
    };
    let row_count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM tenant_members WHERE tenant_id=$1 AND user_id=$2")
            .bind(tenant.id.get())
            .bind(user.id.get())
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(row_count, 1);
    let create_success: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit_events \
         WHERE action='member.create' AND result='success'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let create_failure: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit_events \
         WHERE action='member.create' AND result='failure'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(create_success, 1);
    assert_eq!(create_failure, 1);

    members
        .update_for_platform(
            tenant.id,
            created.id,
            MemberChanges {
                status: Some(MemberStatus::Removed),
            },
            actor(&ids),
        )
        .await
        .unwrap();
    let third = actor(&ids);
    let fourth = actor(&ids);
    let (one, two) = tokio::join!(
        members.restore_for_platform(tenant.id, created.id, third),
        members.restore_for_platform(tenant.id, created.id, fourth),
    );
    match (one, two) {
        (Ok(first), Err(MemberError::InvalidTransition))
        | (Err(MemberError::InvalidTransition), Ok(first)) => {
            assert_eq!(first.id, created.id);
            assert_eq!(first.status, MemberStatus::Active);
        }
        other => panic!("expected one restore and one conflict, got {other:?}"),
    }
    assert_eq!(
        members
            .get_for_platform(tenant.id, created.id)
            .await
            .unwrap()
            .status,
        MemberStatus::Active
    );
    let restore_success: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit_events \
         WHERE action='member.restore' AND result='success'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let restore_failure: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit_events \
         WHERE action='member.restore' AND result='failure'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(restore_success, 1);
    assert_eq!(restore_failure, 1);
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn resolve_active_requires_active_user_tenant_and_membership(pool: PgPool) {
    let ids = Arc::new(SnowflakeGenerator::new(34).unwrap());
    let services = common::services(pool.clone(), ids.clone());
    let tenant_a = create_tenant(&services, &ids, "resolve-a").await;
    let tenant_b = create_tenant(&services, &ids, "resolve-b").await;
    let tenant_disabled = create_tenant(&services, &ids, "resolve-disabled").await;
    services
        .tenant
        .update(
            tenant_disabled.id,
            TenantChanges {
                name: None,
                status: Some(TenantStatus::Disabled),
            },
            actor(&ids),
        )
        .await
        .unwrap();
    let active_user = create_user(&services, &ids, "resolve.active").await;
    let disabled_user = create_user(&services, &ids, "resolve.disabled").await;
    services
        .user
        .update(
            disabled_user.id,
            UserChanges {
                status: Some(UserStatus::Disabled),
                ..Default::default()
            },
            actor(&ids),
        )
        .await
        .unwrap();
    let removed_user = create_user(&services, &ids, "resolve.removed").await;
    let disabled_member_user = create_user(&services, &ids, "resolve.member.disabled").await;
    let other_user = create_user(&services, &ids, "resolve.other").await;
    let members = services.member_commands.clone();

    let active_member = members
        .add_for_platform(
            tenant_a.id,
            NewMember {
                user_id: active_user.id,
            },
            actor(&ids),
        )
        .await
        .unwrap();
    let tenant_b_member = members
        .add_for_platform(
            tenant_b.id,
            NewMember {
                user_id: active_user.id,
            },
            actor(&ids),
        )
        .await
        .unwrap();
    members
        .add_for_platform(
            tenant_disabled.id,
            NewMember {
                user_id: active_user.id,
            },
            actor(&ids),
        )
        .await
        .unwrap();
    members
        .add_for_platform(
            tenant_a.id,
            NewMember {
                user_id: disabled_user.id,
            },
            actor(&ids),
        )
        .await
        .unwrap();
    let removed_member = members
        .add_for_platform(
            tenant_a.id,
            NewMember {
                user_id: removed_user.id,
            },
            actor(&ids),
        )
        .await
        .unwrap();
    members
        .update_for_platform(
            tenant_a.id,
            removed_member.id,
            MemberChanges {
                status: Some(MemberStatus::Removed),
            },
            actor(&ids),
        )
        .await
        .unwrap();
    let disabled_member = members
        .add_for_platform(
            tenant_a.id,
            NewMember {
                user_id: disabled_member_user.id,
            },
            actor(&ids),
        )
        .await
        .unwrap();
    members
        .update_for_platform(
            tenant_a.id,
            disabled_member.id,
            MemberChanges {
                status: Some(MemberStatus::Disabled),
            },
            actor(&ids),
        )
        .await
        .unwrap();

    assert_eq!(
        members
            .resolve_active(active_user.id, tenant_a.id)
            .await
            .unwrap(),
        active_member.id
    );
    assert_eq!(
        members
            .resolve_active(active_user.id, tenant_b.id)
            .await
            .unwrap(),
        tenant_b_member.id
    );

    let denied: Vec<Result<SnowflakeId, MemberError>> = vec![
        members
            .resolve_active(ids.next_id().unwrap(), tenant_a.id)
            .await,
        members
            .resolve_active(active_user.id, ids.next_id().unwrap())
            .await,
        members.resolve_active(disabled_user.id, tenant_a.id).await,
        members
            .resolve_active(active_user.id, tenant_disabled.id)
            .await,
        members.resolve_active(removed_user.id, tenant_a.id).await,
        members
            .resolve_active(disabled_member_user.id, tenant_a.id)
            .await,
        members.resolve_active(other_user.id, tenant_a.id).await,
    ];
    for result in denied {
        let error = result.unwrap_err();
        assert!(matches!(error, MemberError::TenantAccessDenied));
        assert_eq!(error.code(), "TENANT.ACCESS_DENIED");
    }
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn platform_member_http_contract_enforces_scope_permissions_and_no_delete(pool: PgPool) {
    let ids = common::ids();
    let harness = platform_harness(
        pool.clone(),
        ids.clone(),
        &["platform:member:read", "platform:member:write"],
    );
    let tenant_a = create_tenant(&harness.state.services, &ids, "http-members-a").await;
    let tenant_b = create_tenant(&harness.state.services, &ids, "http-members-b").await;
    let user_a = create_user(&harness.state.services, &ids, "http.member.a").await;
    let user_b = create_user(&harness.state.services, &ids, "http.member.b").await;
    let tenant_b_member = harness
        .state
        .services
        .member_commands
        .add_for_platform(tenant_b.id, NewMember { user_id: user_b.id }, actor(&ids))
        .await
        .unwrap();
    let collection = format!("/api/v1/tenants/{}/members", tenant_a.id);
    let tenant_a_header = tenant_a.id.to_string();
    let tenant_b_header = tenant_b.id.to_string();

    let unauthenticated = request(
        &harness.router,
        Method::POST,
        &collection,
        None,
        Some(json!({"user_id": user_a.id.to_string()})),
        &[],
    )
    .await;
    assert_error(
        &unauthenticated,
        StatusCode::UNAUTHORIZED,
        "AUTH.AUTHENTICATION_REQUIRED",
    );
    let create = request(
        &harness.router,
        Method::POST,
        &collection,
        Some(PLATFORM_TOKEN),
        Some(json!({"user_id": user_a.id.to_string()})),
        &[],
    )
    .await;
    assert_eq!(create.status, StatusCode::OK);
    let created = create.json();
    let member_id = created["data"]["id"].as_str().unwrap().to_owned();
    assert_eq!(
        create.headers.get(header::LOCATION).unwrap(),
        format!("{collection}/{member_id}").as_str()
    );
    assert_eq!(created["data"]["tenant_id"], tenant_a.id.to_string());
    assert_eq!(created["data"]["user_id"], user_a.id.to_string());
    assert_eq!(created["data"]["status"], "active");
    assert_eq!(created["data"].as_object().unwrap().len(), 6);
    assert_eq!(
        create
            .headers
            .get("x-request-id")
            .unwrap()
            .to_str()
            .unwrap(),
        created["request_id"].as_str().unwrap()
    );

    let duplicate = request(
        &harness.router,
        Method::POST,
        &collection,
        Some(PLATFORM_TOKEN),
        Some(json!({"user_id": user_a.id.to_string()})),
        &[],
    )
    .await;
    assert_error(&duplicate, StatusCode::CONFLICT, "MEMBER.ALREADY_EXISTS");
    let pair_count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM tenant_members WHERE tenant_id=$1 AND user_id=$2")
            .bind(tenant_a.id.get())
            .bind(user_a.id.get())
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(pair_count, 1);

    let unknown_field = request(
        &harness.router,
        Method::POST,
        &collection,
        Some(PLATFORM_TOKEN),
        Some(json!({
            "user_id": user_b.id.to_string(),
            "tenant_id": tenant_b.id.to_string()
        })),
        &[],
    )
    .await;
    assert_error(
        &unknown_field,
        StatusCode::BAD_REQUEST,
        "COMMON.BAD_REQUEST",
    );
    let missing_user = request(
        &harness.router,
        Method::POST,
        &collection,
        Some(PLATFORM_TOKEN),
        Some(json!({"user_id": "9007199254740993"})),
        &[],
    )
    .await;
    assert_error(
        &missing_user,
        StatusCode::NOT_FOUND,
        "MEMBER.USER_NOT_FOUND",
    );
    let missing_tenant_collection = "/api/v1/tenants/9007199254740993/members";
    let missing_tenant_create = request(
        &harness.router,
        Method::POST,
        missing_tenant_collection,
        Some(PLATFORM_TOKEN),
        Some(json!({"user_id": user_b.id.to_string()})),
        &[],
    )
    .await;
    assert_error(
        &missing_tenant_create,
        StatusCode::NOT_FOUND,
        "TENANT.NOT_FOUND",
    );
    let missing_tenant_list = request(
        &harness.router,
        Method::GET,
        missing_tenant_collection,
        Some(PLATFORM_TOKEN),
        None,
        &[],
    )
    .await;
    assert_error(
        &missing_tenant_list,
        StatusCode::NOT_FOUND,
        "TENANT.NOT_FOUND",
    );

    let listed = request(
        &harness.router,
        Method::GET,
        &format!("{collection}?status=active&sort=-created_at&page_size=1"),
        Some(PLATFORM_TOKEN),
        None,
        &[],
    )
    .await;
    assert_eq!(listed.status, StatusCode::OK);
    let listed_body = listed.json();
    assert_eq!(listed_body["data"].as_array().unwrap().len(), 1);
    assert_eq!(listed_body["data"][0]["id"], member_id);
    assert_eq!(listed_body["pagination"]["total"], 1);
    assert_eq!(listed_body["pagination"]["total_pages"], 1);
    assert_eq!(listed_body["pagination"]["has_next"], false);

    let header_selected = request(
        &harness.router,
        Method::GET,
        &collection,
        Some(PLATFORM_TOKEN),
        None,
        &[("x-tenant-id", tenant_b_header.as_str())],
    )
    .await;
    assert_eq!(header_selected.status, StatusCode::OK);
    assert_eq!(header_selected.json()["data"][0]["id"], member_id);
    assert_eq!(
        header_selected.json()["data"][0]["tenant_id"],
        tenant_a_header
    );

    for (uri, status, code) in [
        (
            format!("{collection}?status=paused"),
            StatusCode::UNPROCESSABLE_ENTITY,
            "MEMBER.VALIDATION_FAILED",
        ),
        (
            format!("{collection}?sort=user_id"),
            StatusCode::UNPROCESSABLE_ENTITY,
            "MEMBER.VALIDATION_FAILED",
        ),
        (
            format!("{collection}?tenant_id={}", tenant_b.id),
            StatusCode::BAD_REQUEST,
            "COMMON.BAD_REQUEST",
        ),
    ] {
        let response = request(
            &harness.router,
            Method::GET,
            &uri,
            Some(PLATFORM_TOKEN),
            None,
            &[],
        )
        .await;
        assert_error(&response, status, code);
    }

    let cross_tenant_get = request(
        &harness.router,
        Method::GET,
        &format!("{collection}/{}", tenant_b_member.id),
        Some(PLATFORM_TOKEN),
        None,
        &[],
    )
    .await;
    assert_error(&cross_tenant_get, StatusCode::NOT_FOUND, "MEMBER.NOT_FOUND");
    let cross_tenant_update = request(
        &harness.router,
        Method::PATCH,
        &format!("{collection}/{}", tenant_b_member.id),
        Some(PLATFORM_TOKEN),
        Some(json!({"status": "disabled"})),
        &[],
    )
    .await;
    assert_error(
        &cross_tenant_update,
        StatusCode::NOT_FOUND,
        "MEMBER.NOT_FOUND",
    );
    assert_eq!(
        harness
            .state
            .services
            .member_commands
            .get_for_platform(tenant_b.id, tenant_b_member.id)
            .await
            .unwrap()
            .status,
        MemberStatus::Active
    );

    let member_uri = format!("{collection}/{member_id}");
    let before_same: chrono::DateTime<chrono::Utc> =
        sqlx::query_scalar("SELECT updated_at FROM tenant_members WHERE id=$1")
            .bind(member_id.parse::<i64>().unwrap())
            .fetch_one(&pool)
            .await
            .unwrap();
    let same = request(
        &harness.router,
        Method::PATCH,
        &member_uri,
        Some(PLATFORM_TOKEN),
        Some(json!({"status": "active"})),
        &[],
    )
    .await;
    assert_eq!(same.status, StatusCode::OK);
    assert_eq!(same.json()["data"]["status"], "active");
    let after_same: chrono::DateTime<chrono::Utc> =
        sqlx::query_scalar("SELECT updated_at FROM tenant_members WHERE id=$1")
            .bind(member_id.parse::<i64>().unwrap())
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(after_same, before_same);

    for body in [json!({"status": "paused"}), json!({"status": null})] {
        let response = request(
            &harness.router,
            Method::PATCH,
            &member_uri,
            Some(PLATFORM_TOKEN),
            Some(body),
            &[],
        )
        .await;
        assert_error(
            &response,
            StatusCode::UNPROCESSABLE_ENTITY,
            "MEMBER.VALIDATION_FAILED",
        );
    }
    let immutable = request(
        &harness.router,
        Method::PATCH,
        &member_uri,
        Some(PLATFORM_TOKEN),
        Some(json!({"status": "disabled", "user_id": user_b.id.to_string()})),
        &[],
    )
    .await;
    assert_error(&immutable, StatusCode::BAD_REQUEST, "COMMON.BAD_REQUEST");

    let removed = request(
        &harness.router,
        Method::PATCH,
        &member_uri,
        Some(PLATFORM_TOKEN),
        Some(json!({"status": "removed"})),
        &[],
    )
    .await;
    assert_eq!(removed.status, StatusCode::OK);
    assert_eq!(removed.json()["data"]["status"], "removed");
    let restore_via_patch = request(
        &harness.router,
        Method::PATCH,
        &member_uri,
        Some(PLATFORM_TOKEN),
        Some(json!({"status": "active"})),
        &[],
    )
    .await;
    assert_error(
        &restore_via_patch,
        StatusCode::CONFLICT,
        "MEMBER.INVALID_TRANSITION",
    );
    let restore = request(
        &harness.router,
        Method::POST,
        &format!("{member_uri}/restore"),
        Some(PLATFORM_TOKEN),
        None,
        &[],
    )
    .await;
    assert_eq!(restore.status, StatusCode::OK);
    let restored = restore.json();
    assert_eq!(restored["data"]["id"], member_id);
    assert_eq!(
        restored["data"]["created_at"],
        created["data"]["created_at"]
    );
    assert_eq!(restored["data"]["status"], "active");
    let restore_again = request(
        &harness.router,
        Method::POST,
        &format!("{member_uri}/restore"),
        Some(PLATFORM_TOKEN),
        None,
        &[],
    )
    .await;
    assert_error(
        &restore_again,
        StatusCode::CONFLICT,
        "MEMBER.INVALID_TRANSITION",
    );
    let missing_member = request(
        &harness.router,
        Method::GET,
        &format!("{collection}/9007199254740993"),
        Some(PLATFORM_TOKEN),
        None,
        &[],
    )
    .await;
    assert_error(&missing_member, StatusCode::NOT_FOUND, "MEMBER.NOT_FOUND");
    let delete = request(
        &harness.router,
        Method::DELETE,
        &member_uri,
        Some(PLATFORM_TOKEN),
        None,
        &[],
    )
    .await;
    assert_eq!(delete.status, StatusCode::METHOD_NOT_ALLOWED);
    assert_eq!(
        request(
            &harness.router,
            Method::GET,
            &member_uri,
            Some(PLATFORM_TOKEN),
            None,
            &[]
        )
        .await
        .status,
        StatusCode::OK
    );

    let audit_before: i64 = sqlx::query_scalar("SELECT count(*) FROM audit_events")
        .fetch_one(&pool)
        .await
        .unwrap();
    let read_only = platform_harness(pool.clone(), ids.clone(), &["platform:member:read"]);
    let denied_create = request(
        &read_only.router,
        Method::POST,
        &collection,
        Some(PLATFORM_TOKEN),
        Some(json!({"user_id": user_b.id.to_string()})),
        &[],
    )
    .await;
    assert_error(
        &denied_create,
        StatusCode::FORBIDDEN,
        "AUTH.PERMISSION_DENIED",
    );
    let denied_pair_count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM tenant_members WHERE tenant_id=$1 AND user_id=$2")
            .bind(tenant_a.id.get())
            .bind(user_b.id.get())
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(denied_pair_count, 0);
    let audit_after: i64 = sqlx::query_scalar("SELECT count(*) FROM audit_events")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(audit_after, audit_before);

    let write_only = platform_harness(pool.clone(), ids.clone(), &["platform:member:write"]);
    let denied_read = request(
        &write_only.router,
        Method::GET,
        &collection,
        Some(PLATFORM_TOKEN),
        None,
        &[],
    )
    .await;
    assert_error(
        &denied_read,
        StatusCode::FORBIDDEN,
        "AUTH.PERMISSION_DENIED",
    );
    let tenant_scoped = tenant_harness(
        pool,
        ids,
        &["platform:member:read", "platform:member:write"],
    );
    let denied_scope = request(
        &tenant_scoped.router,
        Method::GET,
        &collection,
        Some(TENANT_TOKEN),
        None,
        &[],
    )
    .await;
    assert_error(
        &denied_scope,
        StatusCode::FORBIDDEN,
        "AUTH.PERMISSION_DENIED",
    );
    assert!(tenant_scoped.authorized.lock().unwrap().is_empty());
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn tenant_member_http_contract_uses_only_trusted_tenant_context(pool: PgPool) {
    let ids = common::ids();
    let seed = common::state(pool.clone(), ids.clone());
    let tenant_a = create_tenant(&seed.services, &ids, "tenant-entry-a").await;
    let tenant_b = create_tenant(&seed.services, &ids, "tenant-entry-b").await;
    let operator = create_user(&seed.services, &ids, "tenant.operator").await;
    let bob = create_user(&seed.services, &ids, "tenant.member.bob").await;
    let carol = create_user(&seed.services, &ids, "tenant.member.carol").await;
    let operator_member = seed
        .services
        .member_commands
        .add_for_platform(
            tenant_a.id,
            NewMember {
                user_id: operator.id,
            },
            actor(&ids),
        )
        .await
        .unwrap();
    let tenant_b_member = seed
        .services
        .member_commands
        .add_for_platform(tenant_b.id, NewMember { user_id: bob.id }, actor(&ids))
        .await
        .unwrap();
    let harness = tenant_member_harness(
        pool.clone(),
        ids.clone(),
        &["iam:member:read", "iam:member:write"],
        operator.id,
        tenant_a.id,
        operator_member.id,
    );
    let tenant_a_header = tenant_a.id.to_string();
    let tenant_b_header = tenant_b.id.to_string();
    let trusted_headers = || [("x-tenant-id", "not-an-id")];

    let missing_header = request(
        &harness.router,
        Method::GET,
        "/api/v1/tenant/members",
        Some(TENANT_TOKEN),
        None,
        &[],
    )
    .await;
    assert_eq!(missing_header.status, StatusCode::OK);
    let malformed_header = request(
        &harness.router,
        Method::GET,
        "/api/v1/tenant/members",
        Some(TENANT_TOKEN),
        None,
        &[("x-tenant-id", "not-an-id")],
    )
    .await;
    assert_eq!(malformed_header.status, StatusCode::OK);
    let wrong_tenant_header = request(
        &harness.router,
        Method::GET,
        "/api/v1/tenant/members",
        Some(TENANT_TOKEN),
        None,
        &[("x-tenant-id", tenant_b_header.as_str())],
    )
    .await;
    assert_eq!(wrong_tenant_header.status, StatusCode::OK);
    let wrong_tenant_create = request(
        &harness.router,
        Method::POST,
        "/api/v1/tenant/members",
        Some(TENANT_TOKEN),
        Some(json!({"user_id": carol.id.to_string()})),
        &[("x-tenant-id", tenant_b_header.as_str())],
    )
    .await;
    assert_eq!(wrong_tenant_create.status, StatusCode::OK);
    assert_eq!(
        wrong_tenant_create.json()["data"]["tenant_id"],
        tenant_a_header
    );
    let carol_in_b: i64 =
        sqlx::query_scalar("SELECT count(*) FROM tenant_members WHERE tenant_id=$1 AND user_id=$2")
            .bind(tenant_b.id.get())
            .bind(carol.id.get())
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(carol_in_b, 0);
    let carol_in_a: i64 =
        sqlx::query_scalar("SELECT count(*) FROM tenant_members WHERE tenant_id=$1 AND user_id=$2")
            .bind(tenant_a.id.get())
            .bind(carol.id.get())
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(carol_in_a, 1);

    let listed = request(
        &harness.router,
        Method::GET,
        "/api/v1/tenant/members?status=active&sort=created_at",
        Some(TENANT_TOKEN),
        None,
        &trusted_headers(),
    )
    .await;
    assert_eq!(listed.status, StatusCode::OK);
    let listed_body = listed.json();
    assert_eq!(listed_body["pagination"]["total"], 2);
    assert_eq!(listed_body["data"][0]["id"], operator_member.id.to_string());
    assert_eq!(listed_body["data"][0]["tenant_id"], tenant_a_header);

    let unknown_query = request(
        &harness.router,
        Method::GET,
        &format!("/api/v1/tenant/members?tenant_id={}", tenant_b.id),
        Some(TENANT_TOKEN),
        None,
        &trusted_headers(),
    )
    .await;
    assert_error(
        &unknown_query,
        StatusCode::BAD_REQUEST,
        "COMMON.BAD_REQUEST",
    );
    let unknown_body = request(
        &harness.router,
        Method::POST,
        "/api/v1/tenant/members",
        Some(TENANT_TOKEN),
        Some(json!({
            "user_id": carol.id.to_string(),
            "tenant_id": tenant_b.id.to_string()
        })),
        &trusted_headers(),
    )
    .await;
    assert_error(&unknown_body, StatusCode::BAD_REQUEST, "COMMON.BAD_REQUEST");

    let create = request(
        &harness.router,
        Method::POST,
        "/api/v1/tenant/members",
        Some(TENANT_TOKEN),
        Some(json!({"user_id": bob.id.to_string()})),
        &trusted_headers(),
    )
    .await;
    assert_eq!(create.status, StatusCode::OK);
    let created = create.json();
    let bob_member_id = created["data"]["id"].as_str().unwrap().to_owned();
    assert_eq!(created["data"]["tenant_id"], tenant_a_header);
    assert_eq!(
        create.headers.get(header::LOCATION).unwrap(),
        format!("/api/v1/tenant/members/{bob_member_id}").as_str()
    );
    let audit = sqlx::query(
        "SELECT tenant_id, actor_type, actor_id, action, before_data, after_data \
         FROM audit_events WHERE resource_id=$1 AND action='member.create' AND result='success'",
    )
    .bind(bob_member_id.parse::<i64>().unwrap())
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        audit.get::<Option<i64>, _>("tenant_id"),
        Some(tenant_a.id.get())
    );
    assert_eq!(audit.get::<String, _>("actor_type"), "tenant");
    assert_eq!(
        audit.get::<Option<i64>, _>("actor_id"),
        Some(operator.id.get())
    );
    assert_eq!(audit.get::<String, _>("action"), "member.create");
    assert!(audit.get::<Option<Value>, _>("before_data").is_none());
    assert!(status_only(
        &audit.get::<Option<Value>, _>("after_data").unwrap()
    ));

    let duplicate = request(
        &harness.router,
        Method::POST,
        "/api/v1/tenant/members",
        Some(TENANT_TOKEN),
        Some(json!({"user_id": bob.id.to_string()})),
        &trusted_headers(),
    )
    .await;
    assert_error(&duplicate, StatusCode::CONFLICT, "MEMBER.ALREADY_EXISTS");
    let member_uri = format!("/api/v1/tenant/members/{bob_member_id}");
    let cross_tenant_uri = format!("/api/v1/tenant/members/{}", tenant_b_member.id);
    for (method, body) in [
        (Method::GET, None),
        (Method::PATCH, Some(json!({"status": "disabled"}))),
        (Method::POST, None),
    ] {
        let uri = if method == Method::POST {
            format!("{cross_tenant_uri}/restore")
        } else {
            cross_tenant_uri.clone()
        };
        let response = request(
            &harness.router,
            method,
            &uri,
            Some(TENANT_TOKEN),
            body,
            &trusted_headers(),
        )
        .await;
        assert_error(&response, StatusCode::NOT_FOUND, "MEMBER.NOT_FOUND");
    }
    assert_eq!(
        seed.services
            .member_commands
            .get_for_platform(tenant_b.id, tenant_b_member.id)
            .await
            .unwrap()
            .status,
        MemberStatus::Active
    );

    let disabled = request(
        &harness.router,
        Method::PATCH,
        &member_uri,
        Some(TENANT_TOKEN),
        Some(json!({"status": "disabled"})),
        &trusted_headers(),
    )
    .await;
    assert_eq!(disabled.status, StatusCode::OK);
    assert_eq!(disabled.json()["data"]["status"], "disabled");
    let disabled_restore = request(
        &harness.router,
        Method::POST,
        &format!("{member_uri}/restore"),
        Some(TENANT_TOKEN),
        None,
        &trusted_headers(),
    )
    .await;
    assert_error(
        &disabled_restore,
        StatusCode::CONFLICT,
        "MEMBER.INVALID_TRANSITION",
    );
    let removed = request(
        &harness.router,
        Method::PATCH,
        &member_uri,
        Some(TENANT_TOKEN),
        Some(json!({"status": "removed"})),
        &trusted_headers(),
    )
    .await;
    assert_eq!(removed.status, StatusCode::OK);
    assert_eq!(removed.json()["data"]["status"], "removed");
    let restored = request(
        &harness.router,
        Method::POST,
        &format!("{member_uri}/restore"),
        Some(TENANT_TOKEN),
        None,
        &trusted_headers(),
    )
    .await;
    assert_eq!(restored.status, StatusCode::OK);
    assert_eq!(restored.json()["data"]["id"], bob_member_id);
    assert_eq!(
        restored.json()["data"]["created_at"],
        created["data"]["created_at"]
    );
    assert_eq!(restored.json()["data"]["status"], "active");
    let delete = request(
        &harness.router,
        Method::DELETE,
        &member_uri,
        Some(TENANT_TOKEN),
        None,
        &trusted_headers(),
    )
    .await;
    assert_eq!(delete.status, StatusCode::METHOD_NOT_ALLOWED);

    let read_only = tenant_member_harness(
        pool.clone(),
        ids.clone(),
        &["iam:member:read"],
        operator.id,
        tenant_a.id,
        operator_member.id,
    );
    let carol_in_a_before: i64 =
        sqlx::query_scalar("SELECT count(*) FROM tenant_members WHERE tenant_id=$1 AND user_id=$2")
            .bind(tenant_a.id.get())
            .bind(carol.id.get())
            .fetch_one(&pool)
            .await
            .unwrap();
    let denied_create = request(
        &read_only.router,
        Method::POST,
        "/api/v1/tenant/members",
        Some(TENANT_TOKEN),
        Some(json!({"user_id": carol.id.to_string()})),
        &trusted_headers(),
    )
    .await;
    assert_error(
        &denied_create,
        StatusCode::FORBIDDEN,
        "AUTH.PERMISSION_DENIED",
    );
    let carol_in_a: i64 =
        sqlx::query_scalar("SELECT count(*) FROM tenant_members WHERE tenant_id=$1 AND user_id=$2")
            .bind(tenant_a.id.get())
            .bind(carol.id.get())
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(carol_in_a, carol_in_a_before);

    let write_only = tenant_member_harness(
        pool,
        ids,
        &["iam:member:write"],
        operator.id,
        tenant_a.id,
        operator_member.id,
    );
    let denied_read = request(
        &write_only.router,
        Method::GET,
        "/api/v1/tenant/members",
        Some(TENANT_TOKEN),
        None,
        &trusted_headers(),
    )
    .await;
    assert_error(
        &denied_read,
        StatusCode::FORBIDDEN,
        "AUTH.PERMISSION_DENIED",
    );
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn production_router_uses_live_membership_and_never_grants_named_permissions_from_login(
    pool: PgPool,
) {
    let ids = common::ids();
    let state = common::state(pool, ids.clone());
    let tenant = create_tenant(&state.services, &ids, "production-tenant").await;
    let user = create_user(&state.services, &ids, "production.member").await;
    let target_user = create_user(&state.services, &ids, "production.target").await;
    let member = state
        .services
        .member_commands
        .add_for_platform(tenant.id, NewMember { user_id: user.id }, actor(&ids))
        .await
        .unwrap();
    let password = "{{SECRET_4sy4ta9k}}";
    state
        .services
        .credential_commands
        .set_password(
            user.id,
            SecretString::from(password.to_owned()),
            actor(&ids),
        )
        .await
        .unwrap();
    let router = iam_api::build_router(state.clone(), HttpOptions::default()).unwrap();
    let login = request(
        &router,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({
            "username": user.username,
            "password": password,
            "tenant_id": tenant.id.to_string()
        })),
        &[],
    )
    .await;
    assert_eq!(login.status, StatusCode::OK);
    let access_token = login.json()["data"]["access_token"]
        .as_str()
        .unwrap()
        .to_owned();
    let tenant_header = tenant.id.to_string();
    let tenant_before = state.services.tenant.get(tenant.id).await.unwrap();
    let member_before = state
        .services
        .member_commands
        .get_for_platform(tenant.id, member.id)
        .await
        .unwrap();
    let audit_before: i64 = sqlx::query_scalar("SELECT count(*) FROM audit_events")
        .fetch_one(&state.services.pool)
        .await
        .unwrap();

    let invalid_token = request(
        &router,
        Method::GET,
        "/api/v1/tenant/members",
        Some("forged-token"),
        None,
        &[("x-tenant-id", "not-an-id")],
    )
    .await;
    assert_error(
        &invalid_token,
        StatusCode::UNAUTHORIZED,
        "AUTH.AUTHENTICATION_REQUIRED",
    );
    let malformed_header = request(
        &router,
        Method::GET,
        "/api/v1/tenant/members",
        Some(&access_token),
        None,
        &[("x-tenant-id", "not-an-id")],
    )
    .await;
    assert_error(
        &malformed_header,
        StatusCode::FORBIDDEN,
        "AUTH.PERMISSION_DENIED",
    );

    let platform_denied = request(
        &router,
        Method::GET,
        "/api/v1/tenants",
        Some(&access_token),
        None,
        &[],
    )
    .await;
    assert_error(
        &platform_denied,
        StatusCode::FORBIDDEN,
        "AUTH.PERMISSION_DENIED",
    );
    let tenant_named_permission_denied = request(
        &router,
        Method::GET,
        "/api/v1/tenant/members",
        Some(&access_token),
        None,
        &[("x-tenant-id", tenant_header.as_str())],
    )
    .await;
    assert_error(
        &tenant_named_permission_denied,
        StatusCode::FORBIDDEN,
        "AUTH.PERMISSION_DENIED",
    );
    let tenant_named_permission_create_denied = request(
        &router,
        Method::POST,
        "/api/v1/tenant/members",
        Some(&access_token),
        Some(json!({"user_id": target_user.id.to_string()})),
        &[("x-tenant-id", tenant_header.as_str())],
    )
    .await;
    assert_error(
        &tenant_named_permission_create_denied,
        StatusCode::FORBIDDEN,
        "AUTH.PERMISSION_DENIED",
    );
    let member_count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM tenant_members WHERE tenant_id=$1")
            .bind(tenant.id.get())
            .fetch_one(&state.services.pool)
            .await
            .unwrap();
    assert_eq!(member_count, 1);
    let tenant_after_denied = state.services.tenant.get(tenant.id).await.unwrap();
    assert_eq!(tenant_after_denied.status, tenant_before.status);
    assert_eq!(tenant_after_denied.updated_at, tenant_before.updated_at);
    let member_after_denied = state
        .services
        .member_commands
        .get_for_platform(tenant.id, member.id)
        .await
        .unwrap();
    assert_eq!(member_after_denied.status, member_before.status);
    assert_eq!(member_after_denied.updated_at, member_before.updated_at);
    let audit_after_denied: i64 = sqlx::query_scalar("SELECT count(*) FROM audit_events")
        .fetch_one(&state.services.pool)
        .await
        .unwrap();
    assert_eq!(audit_after_denied, audit_before);

    let missing_tenant = ids.next_id().unwrap();
    let missing_tenant_header = missing_tenant.to_string();
    let missing_tenant_denied = request(
        &router,
        Method::GET,
        "/api/v1/tenant/members",
        Some(&access_token),
        None,
        &[("x-tenant-id", missing_tenant_header.as_str())],
    )
    .await;
    assert_error(
        &missing_tenant_denied,
        StatusCode::FORBIDDEN,
        "AUTH.PERMISSION_DENIED",
    );

    state
        .services
        .member_commands
        .update_for_platform(
            tenant.id,
            member.id,
            MemberChanges {
                status: Some(MemberStatus::Disabled),
            },
            actor(&ids),
        )
        .await
        .unwrap();
    let disabled_member_denied = request(
        &router,
        Method::GET,
        "/api/v1/tenant/members",
        Some(&access_token),
        None,
        &[("x-tenant-id", tenant_header.as_str())],
    )
    .await;
    assert_error(
        &disabled_member_denied,
        StatusCode::FORBIDDEN,
        "TENANT.ACCESS_DENIED",
    );

    state
        .services
        .member_commands
        .update_for_platform(
            tenant.id,
            member.id,
            MemberChanges {
                status: Some(MemberStatus::Removed),
            },
            actor(&ids),
        )
        .await
        .unwrap();
    let removed_denied = request(
        &router,
        Method::GET,
        "/api/v1/tenant/members",
        Some(&access_token),
        None,
        &[("x-tenant-id", tenant_header.as_str())],
    )
    .await;
    assert_error(
        &removed_denied,
        StatusCode::FORBIDDEN,
        "TENANT.ACCESS_DENIED",
    );

    state
        .services
        .member_commands
        .restore_for_platform(tenant.id, member.id, actor(&ids))
        .await
        .unwrap();
    state
        .services
        .tenant
        .update(
            tenant.id,
            TenantChanges {
                name: None,
                status: Some(TenantStatus::Disabled),
            },
            actor(&ids),
        )
        .await
        .unwrap();
    let disabled_tenant_denied = request(
        &router,
        Method::GET,
        "/api/v1/tenant/members",
        Some(&access_token),
        None,
        &[("x-tenant-id", tenant_header.as_str())],
    )
    .await;
    assert_error(
        &disabled_tenant_denied,
        StatusCode::FORBIDDEN,
        "TENANT.ACCESS_DENIED",
    );

    state
        .services
        .tenant
        .update(
            tenant.id,
            TenantChanges {
                name: None,
                status: Some(TenantStatus::Active),
            },
            actor(&ids),
        )
        .await
        .unwrap();
    state
        .services
        .user
        .update(
            user.id,
            UserChanges {
                status: Some(UserStatus::Disabled),
                ..Default::default()
            },
            actor(&ids),
        )
        .await
        .unwrap();
    let disabled_user_denied = request(
        &router,
        Method::GET,
        "/api/v1/tenant/members",
        Some(&access_token),
        None,
        &[("x-tenant-id", tenant_header.as_str())],
    )
    .await;
    assert_error(
        &disabled_user_denied,
        StatusCode::FORBIDDEN,
        "TENANT.ACCESS_DENIED",
    );
    let disabled_user_malformed_header = request(
        &router,
        Method::GET,
        "/api/v1/tenant/members",
        Some(&access_token),
        None,
        &[("x-tenant-id", "not-an-id")],
    )
    .await;
    assert_error(
        &disabled_user_malformed_header,
        StatusCode::FORBIDDEN,
        "TENANT.ACCESS_DENIED",
    );
}
