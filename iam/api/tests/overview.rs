mod common;

use axum::http::{Method, StatusCode, header};
use common::{
    PLATFORM_TOKEN, TENANT_TOKEN, TestResponse, ids, platform_harness, request, state,
    tenant_member_harness,
};
use iam_api::{AuditActor, MemberChanges, MemberStatus, NewMember, NewTenant, NewUser};
use iam_database::PgPool;
use iam_http::{RequestId, SnowflakeGenerator, SnowflakeId};
use serde_json::Value;

fn actor(ids: &SnowflakeGenerator) -> AuditActor {
    AuditActor {
        request_id: RequestId::now_v7(),
        actor_id: ids.next_id().unwrap(),
    }
}

fn assert_error(response: &TestResponse, status: StatusCode, code: &str) -> Value {
    assert_eq!(response.status, status);
    assert_eq!(
        response.headers.get(header::CONTENT_TYPE).unwrap(),
        "application/json"
    );
    let body = response.json();
    assert_eq!(body["code"], code);
    assert!(body["data"].is_null());
    assert_eq!(
        response
            .headers
            .get("x-request-id")
            .unwrap()
            .to_str()
            .unwrap(),
        body["request_id"].as_str().unwrap()
    );
    body
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn tenant_overview_returns_scoped_profile_runtime_and_aggregate_counts(pool: PgPool) {
    let ids = ids();
    let services = state(pool.clone(), ids.clone()).services;
    let alpha = services
        .tenant
        .create(
            NewTenant {
                code: "overview-alpha".into(),
                name: "Overview Alpha".into(),
            },
            actor(&ids),
        )
        .await
        .unwrap();
    let beta = services
        .tenant
        .create(
            NewTenant {
                code: "overview-beta".into(),
                name: "Overview Beta".into(),
            },
            actor(&ids),
        )
        .await
        .unwrap();
    let mut users = Vec::new();
    for index in 0..4 {
        users.push(
            services
                .user
                .create(
                    NewUser {
                        username: format!("overview.user.{index}"),
                        email: format!("overview.user.{index}@example.com"),
                        display_name: None,
                    },
                    actor(&ids),
                )
                .await
                .unwrap(),
        );
    }

    let active_member = services
        .member_commands
        .add_trusted(
            alpha.id,
            NewMember {
                user_id: users[0].id,
            },
            actor(&ids),
        )
        .await
        .unwrap();
    let disabled_member = services
        .member_commands
        .add_trusted(
            alpha.id,
            NewMember {
                user_id: users[1].id,
            },
            actor(&ids),
        )
        .await
        .unwrap();
    services
        .member_commands
        .update_trusted(
            alpha.id,
            disabled_member.id,
            MemberChanges {
                status: Some(MemberStatus::Disabled),
            },
            actor(&ids),
        )
        .await
        .unwrap();
    let removed_member = services
        .member_commands
        .add_trusted(
            alpha.id,
            NewMember {
                user_id: users[2].id,
            },
            actor(&ids),
        )
        .await
        .unwrap();
    services
        .member_commands
        .update_trusted(
            alpha.id,
            removed_member.id,
            MemberChanges {
                status: Some(MemberStatus::Removed),
            },
            actor(&ids),
        )
        .await
        .unwrap();
    let beta_member = services
        .member_commands
        .add_trusted(
            beta.id,
            NewMember {
                user_id: users[3].id,
            },
            actor(&ids),
        )
        .await
        .unwrap();

    services.role.sync_system_roles().await.unwrap();
    sqlx::query(
        "INSERT INTO roles (id, tenant_id, domain, code, name, status, is_system) VALUES \
         (9001, $1, 'tenant:' || $1::text, 'analyst', 'Analyst', 'active', FALSE), \
         (9002, $1, 'tenant:' || $1::text, 'auditor', 'Auditor', 'disabled', FALSE)",
    )
    .bind(alpha.id.get())
    .execute(&pool)
    .await
    .unwrap();
    let role_read_permission: i64 =
        sqlx::query_scalar("SELECT id FROM permissions WHERE code = 'iam:role:read'")
            .fetch_one(&pool)
            .await
            .unwrap();
    let admin_role: i64 =
        sqlx::query_scalar("SELECT id FROM roles WHERE tenant_id = $1 AND code = 'tenant_admin'")
            .bind(alpha.id.get())
            .fetch_one(&pool)
            .await
            .unwrap();
    sqlx::query(
        "INSERT INTO role_permissions (id, tenant_id, domain, role_id, permission_id, granted_by) \
         VALUES (9101, $1, 'tenant:' || $1::text, 9001, $2, 1)",
    )
    .bind(alpha.id.get())
    .bind(role_read_permission)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO tenant_member_roles (id, tenant_id, domain, member_id, role_id, assigned_by) VALUES \
         (9201, $1, 'tenant:' || $1::text, $2, $3, 1), \
         (9202, $1, 'tenant:' || $1::text, $4, 9001, 1)",
    )
    .bind(alpha.id.get())
    .bind(active_member.id.get())
    .bind(admin_role)
    .bind(disabled_member.id.get())
    .execute(&pool)
    .await
    .unwrap();

    sqlx::query("UPDATE tenants SET created_at = NOW() - INTERVAL '2 days' WHERE id = $1")
        .bind(alpha.id.get())
        .execute(&pool)
        .await
        .unwrap();

    let harness = tenant_member_harness(
        pool.clone(),
        ids.clone(),
        &["iam:overview:read"],
        users[0].id,
        alpha.id,
        active_member.id,
    );
    let response = request(
        &harness.router,
        Method::GET,
        "/api/v1/tenant/overview",
        Some(TENANT_TOKEN),
        None,
        &[("x-tenant-id", &beta.id.to_string())],
    )
    .await;
    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(
        response.headers.get(header::CONTENT_TYPE).unwrap(),
        "application/json"
    );
    let body = response.json();
    assert_eq!(body["code"], 200);
    assert_eq!(body["message"], "success");
    assert_eq!(
        body["request_id"],
        response
            .headers
            .get("x-request-id")
            .unwrap()
            .to_str()
            .unwrap()
    );
    let data = &body["data"];
    assert_eq!(data.as_object().unwrap().len(), 19);
    assert_eq!(data["tenant_id"], alpha.id.to_string());
    assert_eq!(data["code"], "overview-alpha");
    assert_eq!(data["name"], "Overview Alpha");
    assert_eq!(data["status"], "active");
    let runtime_seconds = data["runtime_seconds"].as_u64().unwrap();
    assert!(
        (172_800..176_400).contains(&runtime_seconds),
        "unexpected runtime_seconds: {runtime_seconds}"
    );
    assert_eq!(data["member_count"], 3);
    assert_eq!(data["active_member_count"], 1);
    assert_eq!(data["disabled_member_count"], 1);
    assert_eq!(data["removed_member_count"], 1);
    assert_eq!(data["role_count"], 3);
    assert_eq!(data["active_role_count"], 2);
    assert_eq!(data["disabled_role_count"], 1);
    assert_eq!(data["system_role_count"], 1);
    assert_eq!(data["custom_role_count"], 2);
    assert_eq!(data["available_permission_count"], 11);
    assert_eq!(data["member_role_assignment_count"], 2);
    assert_eq!(data["role_permission_grant_count"], 12);

    let beta_harness = tenant_member_harness(
        pool,
        ids,
        &["iam:overview:read"],
        users[3].id,
        beta.id,
        beta_member.id,
    );
    let beta_response = request(
        &beta_harness.router,
        Method::GET,
        "/api/v1/tenant/overview",
        Some(TENANT_TOKEN),
        None,
        &[],
    )
    .await;
    assert_eq!(beta_response.status, StatusCode::OK);
    let beta_data = beta_response.json()["data"].clone();
    assert_eq!(beta_data["tenant_id"], beta.id.to_string());
    assert_eq!(beta_data["member_count"], 1);
    assert_eq!(beta_data["active_member_count"], 1);
    assert_eq!(beta_data["disabled_member_count"], 0);
    assert_eq!(beta_data["removed_member_count"], 0);
    assert_eq!(beta_data["role_count"], 1);
    assert_eq!(beta_data["active_role_count"], 1);
    assert_eq!(beta_data["disabled_role_count"], 0);
    assert_eq!(beta_data["system_role_count"], 1);
    assert_eq!(beta_data["custom_role_count"], 0);
    assert_eq!(beta_data["member_role_assignment_count"], 0);
    assert_eq!(beta_data["role_permission_grant_count"], 11);
    assert!(beta_data["runtime_seconds"].as_u64().unwrap() < 60);
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn tenant_overview_requires_tenant_scope_and_explicit_permission(pool: PgPool) {
    let ids = ids();
    let default_tenant: SnowflakeId =
        sqlx::query_scalar::<_, i64>("SELECT id FROM tenants WHERE code = 'default'")
            .fetch_one(&pool)
            .await
            .unwrap()
            .try_into()
            .unwrap();

    let denied = tenant_member_harness(
        pool.clone(),
        ids.clone(),
        &["iam:member:read"],
        SnowflakeId::try_from(900_001).unwrap(),
        default_tenant,
        SnowflakeId::try_from(900_002).unwrap(),
    );
    let denied_response = request(
        &denied.router,
        Method::GET,
        "/api/v1/tenant/overview",
        Some(TENANT_TOKEN),
        None,
        &[],
    )
    .await;
    assert_error(
        &denied_response,
        StatusCode::FORBIDDEN,
        "AUTH.PERMISSION_DENIED",
    );
    assert_eq!(
        *denied.authorized.lock().unwrap(),
        vec!["iam:overview:read".to_owned()]
    );

    let allowed = tenant_member_harness(
        pool.clone(),
        ids.clone(),
        &["iam:overview:read"],
        SnowflakeId::try_from(900_001).unwrap(),
        default_tenant,
        SnowflakeId::try_from(900_002).unwrap(),
    );
    let unauthenticated = request(
        &allowed.router,
        Method::GET,
        "/api/v1/tenant/overview",
        None,
        None,
        &[],
    )
    .await;
    assert_error(
        &unauthenticated,
        StatusCode::UNAUTHORIZED,
        "AUTH.AUTHENTICATION_REQUIRED",
    );
    assert!(allowed.authorized.lock().unwrap().is_empty());

    let platform = platform_harness(pool, ids, &["iam:overview:read"]);
    let unscoped = request(
        &platform.router,
        Method::GET,
        "/api/v1/tenant/overview",
        Some(PLATFORM_TOKEN),
        None,
        &[],
    )
    .await;
    assert_error(
        &unscoped,
        StatusCode::UNAUTHORIZED,
        "AUTH.AUTHENTICATION_REQUIRED",
    );
    assert!(platform.authorized.lock().unwrap().is_empty());
}
