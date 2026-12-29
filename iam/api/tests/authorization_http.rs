mod common;

use axum::http::{Method, StatusCode, header};
use common::{
    PLATFORM_TOKEN, TENANT_TOKEN, TestResponse, ids, platform_harness, request,
    tenant_member_harness,
};
use iam_api::{
    AuditActor, Member, MemberChanges, MemberStatus, NewMember, NewTenant, NewUser, Services,
    Tenant, User, UserChanges, UserStatus,
};
use iam_core::{RequestId, SnowflakeGenerator};
use iam_database::PgPool;
use iam_http::HttpOptions;
use secrecy::SecretString;
use serde_json::{Value, json};
use std::sync::Arc;

const TENANT_PERMISSIONS: &[&str] = &[
    "iam:role:read",
    "iam:role:create",
    "iam:role:update",
    "iam:role:delete",
    "iam:role:assign",
    "iam:permission:read",
    "iam:permission:grant",
    "iam:permission:revoke",
];

const PLATFORM_PERMISSIONS: &[&str] = &[
    "platform:resource:read",
    "platform:permission:read",
    "platform:permission:grant",
    "platform:permission:revoke",
    "platform:role:read",
    "platform:role:create",
    "platform:role:update",
    "platform:role:delete",
    "platform:role:assign",
];

fn actor(ids: &SnowflakeGenerator) -> AuditActor {
    AuditActor {
        request_id: RequestId::now_v7(),
        actor_id: ids.next_id().unwrap(),
    }
}

async fn create_tenant(services: &Services, ids: &SnowflakeGenerator, code: &str) -> Tenant {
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

async fn create_user(services: &Services, ids: &SnowflakeGenerator, name: &str) -> User {
    services
        .user
        .create(
            NewUser {
                username: name.into(),
                email: format!("{name}@example.com"),
                display_name: None,
            },
            actor(ids),
        )
        .await
        .unwrap()
}

async fn add_member(
    services: &Services,
    ids: &SnowflakeGenerator,
    tenant: Tenant,
    user: User,
) -> Member {
    services
        .member
        .add_for_platform(tenant.id, NewMember { user_id: user.id }, actor(ids))
        .await
        .unwrap()
}

struct Seed {
    services: Arc<Services>,
    tenant_a: Tenant,
    tenant_b: Tenant,
    operator: User,
    other: User,
    operator_member: Member,
    bob_member: Member,
    other_member: Member,
}

async fn seed(pool: &PgPool, ids: &Arc<SnowflakeGenerator>) -> Seed {
    let state = common::state(pool.clone(), ids.clone());
    let services = state.services.clone();
    let tenant_a = create_tenant(&services, ids, "tenant-a").await;
    let tenant_b = create_tenant(&services, ids, "tenant-b").await;
    let operator = create_user(&services, ids, "operator").await;
    let bob = create_user(&services, ids, "bob").await;
    let other = create_user(&services, ids, "other").await;
    let operator_member = add_member(&services, ids, tenant_a.clone(), operator.clone()).await;
    let bob_member = add_member(&services, ids, tenant_a.clone(), bob.clone()).await;
    let other_member = add_member(&services, ids, tenant_b.clone(), other.clone()).await;
    services.catalog.sync().await.unwrap();
    services.role.sync_system_roles().await.unwrap();
    Seed {
        services,
        tenant_a,
        tenant_b,
        operator,
        other,
        operator_member,
        bob_member,
        other_member,
    }
}

fn assert_problem(response: &TestResponse, status: StatusCode, code: &str) -> Value {
    assert_eq!(response.status, status);
    assert_eq!(
        response.headers.get(header::CONTENT_TYPE).unwrap(),
        "application/problem+json"
    );
    let body = response.json();
    assert_eq!(body["code"], code);
    let request_id = body["request_id"].as_str().unwrap();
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

fn assert_no_content(response: &TestResponse) {
    assert_eq!(response.status, StatusCode::NO_CONTENT);
    assert!(response.body.is_empty());
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn tenant_authorization_http_contract_is_scoped_versioned_and_side_effect_free(pool: PgPool) {
    let ids = ids();
    let seed = seed(&pool, &ids).await;
    let harness = tenant_member_harness(
        pool.clone(),
        ids.clone(),
        TENANT_PERMISSIONS,
        seed.operator.id,
        seed.tenant_a.id,
        seed.operator_member.id,
    );
    let tenant_a_header = seed.tenant_a.id.to_string();
    let tenant_b_header = seed.tenant_b.id.to_string();
    let headers = || [("x-tenant-id", tenant_a_header.as_str())];

    let created = request(
        &harness.router,
        Method::POST,
        "/api/v1/tenant/roles",
        Some(TENANT_TOKEN),
        Some(json!({
            "code": "  Analyst  ",
            "name": "  Tenant Analyst  ",
            "description": "  Reviews tenant access  "
        })),
        &headers(),
    )
    .await;
    assert_eq!(created.status, StatusCode::CREATED);
    let created_body = created.json();
    let role_id = created_body["data"]["id"].as_str().unwrap().to_owned();
    assert_eq!(
        created.headers.get(header::LOCATION).unwrap(),
        format!("/api/v1/tenant/roles/{role_id}").as_str()
    );
    assert_eq!(
        created_body["data"]["tenant_id"],
        seed.tenant_a.id.to_string()
    );
    assert_eq!(created_body["data"]["code"], "analyst");
    assert_eq!(created_body["data"]["name"], "Tenant Analyst");
    assert_eq!(created_body["data"]["description"], "Reviews tenant access");
    assert_eq!(created_body["data"]["status"], "active");
    assert_eq!(created_body["data"]["is_system"], false);
    assert_eq!(created_body["data"]["version"], 1);
    assert_eq!(created_body["data"].as_object().unwrap().len(), 10);

    let unknown_field = request(
        &harness.router,
        Method::POST,
        "/api/v1/tenant/roles",
        Some(TENANT_TOKEN),
        Some(json!({
            "code": "forged",
            "name": "Forged",
            "tenant_id": seed.tenant_b.id.to_string()
        })),
        &headers(),
    )
    .await;
    assert_problem(
        &unknown_field,
        StatusCode::BAD_REQUEST,
        "COMMON.BAD_REQUEST",
    );
    let forged_count: i64 = sqlx::query_scalar("SELECT count(*) FROM roles WHERE code = 'forged'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(forged_count, 0);

    let conflict = request(
        &harness.router,
        Method::POST,
        "/api/v1/tenant/roles",
        Some(TENANT_TOKEN),
        Some(json!({"code": "ANALYST", "name": "Duplicate"})),
        &headers(),
    )
    .await;
    assert_problem(&conflict, StatusCode::CONFLICT, "ROLE.CODE_CONFLICT");

    let invalid = request(
        &harness.router,
        Method::POST,
        "/api/v1/tenant/roles",
        Some(TENANT_TOKEN),
        Some(json!({"code": "x", "name": "Invalid"})),
        &headers(),
    )
    .await;
    let invalid_body = assert_problem(
        &invalid,
        StatusCode::UNPROCESSABLE_ENTITY,
        "ROLE.VALIDATION_FAILED",
    );
    assert_eq!(invalid_body["errors"][0]["field"], "code");

    let second = request(
        &harness.router,
        Method::POST,
        "/api/v1/tenant/roles",
        Some(TENANT_TOKEN),
        Some(json!({"code": "viewer", "name": "Viewer"})),
        &headers(),
    )
    .await;
    assert_eq!(second.status, StatusCode::CREATED);

    let listed = request(
        &harness.router,
        Method::GET,
        "/api/v1/tenant/roles?page=1&page_size=1&sort=code",
        Some(TENANT_TOKEN),
        None,
        &headers(),
    )
    .await;
    assert_eq!(listed.status, StatusCode::OK);
    let listed_body = listed.json();
    assert_eq!(listed_body["data"].as_array().unwrap().len(), 1);
    assert_eq!(listed_body["pagination"]["total"], 3);
    assert_eq!(listed_body["pagination"]["total_pages"], 3);
    assert_eq!(listed_body["pagination"]["has_next"], true);
    assert_eq!(
        listed_body["data"][0]["tenant_id"],
        seed.tenant_a.id.to_string()
    );

    let filtered = request(
        &harness.router,
        Method::GET,
        "/api/v1/tenant/roles?status=active&is_system=false&q=anal",
        Some(TENANT_TOKEN),
        None,
        &headers(),
    )
    .await;
    assert_eq!(filtered.status, StatusCode::OK);
    assert_eq!(filtered.json()["pagination"]["total"], 1);
    assert_eq!(filtered.json()["data"][0]["id"], role_id);

    let scope_query = request(
        &harness.router,
        Method::GET,
        "/api/v1/tenant/roles?tenant_id=1",
        Some(TENANT_TOKEN),
        None,
        &headers(),
    )
    .await;
    assert_problem(&scope_query, StatusCode::BAD_REQUEST, "COMMON.BAD_REQUEST");

    let bad_status = request(
        &harness.router,
        Method::GET,
        "/api/v1/tenant/roles?status=paused",
        Some(TENANT_TOKEN),
        None,
        &headers(),
    )
    .await;
    assert_problem(
        &bad_status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "ROLE.VALIDATION_FAILED",
    );

    let fetched = request(
        &harness.router,
        Method::GET,
        &format!("/api/v1/tenant/roles/{role_id}"),
        Some(TENANT_TOKEN),
        None,
        &headers(),
    )
    .await;
    assert_eq!(fetched.status, StatusCode::OK);
    assert_eq!(fetched.json()["data"]["id"], role_id);

    let updated = request(
        &harness.router,
        Method::PATCH,
        &format!("/api/v1/tenant/roles/{role_id}"),
        Some(TENANT_TOKEN),
        Some(json!({"name": "Analyst Updated", "description": null, "version": 1})),
        &headers(),
    )
    .await;
    assert_eq!(updated.status, StatusCode::OK);
    let updated_body = updated.json();
    assert_eq!(updated_body["data"]["name"], "Analyst Updated");
    assert!(updated_body["data"]["description"].is_null());
    assert_eq!(updated_body["data"]["version"], 2);

    let stale = request(
        &harness.router,
        Method::PATCH,
        &format!("/api/v1/tenant/roles/{role_id}"),
        Some(TENANT_TOKEN),
        Some(json!({"name": "Stale", "version": 1})),
        &headers(),
    )
    .await;
    assert_problem(
        &stale,
        StatusCode::PRECONDITION_FAILED,
        "ROLE.VERSION_CONFLICT",
    );
    let missing_version = request(
        &harness.router,
        Method::PATCH,
        &format!("/api/v1/tenant/roles/{role_id}"),
        Some(TENANT_TOKEN),
        Some(json!({"name": "No Version"})),
        &headers(),
    )
    .await;
    assert_problem(
        &missing_version,
        StatusCode::UNPROCESSABLE_ENTITY,
        "ROLE.VALIDATION_FAILED",
    );
    let patched_scope = request(
        &harness.router,
        Method::PATCH,
        &format!("/api/v1/tenant/roles/{role_id}"),
        Some(TENANT_TOKEN),
        Some(json!({"tenant_id": seed.tenant_b.id.to_string(), "version": 2})),
        &headers(),
    )
    .await;
    assert_problem(
        &patched_scope,
        StatusCode::BAD_REQUEST,
        "COMMON.BAD_REQUEST",
    );

    let other_harness = tenant_member_harness(
        pool.clone(),
        ids.clone(),
        TENANT_PERMISSIONS,
        seed.other.id,
        seed.tenant_b.id,
        seed.other_member.id,
    );
    let other_headers = || [("x-tenant-id", tenant_b_header.as_str())];
    let other_role = request(
        &other_harness.router,
        Method::POST,
        "/api/v1/tenant/roles",
        Some(TENANT_TOKEN),
        Some(json!({"code": "other", "name": "Other Tenant Role"})),
        &other_headers(),
    )
    .await;
    assert_eq!(other_role.status, StatusCode::CREATED);
    let other_role_id = other_role.json()["data"]["id"].as_str().unwrap().to_owned();

    for response in [
        request(
            &harness.router,
            Method::GET,
            &format!("/api/v1/tenant/roles/{other_role_id}"),
            Some(TENANT_TOKEN),
            None,
            &headers(),
        )
        .await,
        request(
            &harness.router,
            Method::PATCH,
            &format!("/api/v1/tenant/roles/{other_role_id}"),
            Some(TENANT_TOKEN),
            Some(json!({"name": "Cross", "version": 1})),
            &headers(),
        )
        .await,
        request(
            &harness.router,
            Method::DELETE,
            &format!("/api/v1/tenant/roles/{other_role_id}?version=1"),
            Some(TENANT_TOKEN),
            None,
            &headers(),
        )
        .await,
    ] {
        assert_problem(&response, StatusCode::NOT_FOUND, "ROLE.NOT_FOUND");
    }

    let system = request(
        &harness.router,
        Method::GET,
        "/api/v1/tenant/roles?is_system=true",
        Some(TENANT_TOKEN),
        None,
        &headers(),
    )
    .await;
    assert_eq!(system.status, StatusCode::OK);
    assert_eq!(system.json()["pagination"]["total"], 1);
    let system_role_id = system.json()["data"][0]["id"].as_str().unwrap().to_owned();
    let system_updated = request(
        &harness.router,
        Method::PATCH,
        &format!("/api/v1/tenant/roles/{system_role_id}"),
        Some(TENANT_TOKEN),
        Some(json!({"name": "Tampered", "version": 1})),
        &headers(),
    )
    .await;
    assert_problem(
        &system_updated,
        StatusCode::CONFLICT,
        "ROLE.SYSTEM_PROTECTED",
    );
    let system_deleted = request(
        &harness.router,
        Method::DELETE,
        &format!("/api/v1/tenant/roles/{system_role_id}?version=1"),
        Some(TENANT_TOKEN),
        None,
        &headers(),
    )
    .await;
    assert_problem(
        &system_deleted,
        StatusCode::CONFLICT,
        "ROLE.SYSTEM_PROTECTED",
    );

    let catalog = request(
        &harness.router,
        Method::GET,
        "/api/v1/tenant/permissions?page=1&page_size=100",
        Some(TENANT_TOKEN),
        None,
        &headers(),
    )
    .await;
    assert_eq!(catalog.status, StatusCode::OK);
    let catalog_body = catalog.json();
    assert_eq!(catalog_body["pagination"]["total"], 10);
    assert!(
        catalog_body["data"]
            .as_array()
            .unwrap()
            .iter()
            .all(|permission| permission["scope"] == "tenant" && permission["status"] == "active")
    );
    let role_read_permission = catalog_body["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|permission| permission["code"] == "iam:role:read")
        .unwrap();
    let role_read_id = role_read_permission["id"].as_str().unwrap().to_owned();

    let forbidden_query = request(
        &harness.router,
        Method::GET,
        "/api/v1/tenant/permissions?scope=platform",
        Some(TENANT_TOKEN),
        None,
        &headers(),
    )
    .await;
    assert_problem(
        &forbidden_query,
        StatusCode::BAD_REQUEST,
        "COMMON.BAD_REQUEST",
    );

    let granted = request(
        &harness.router,
        Method::POST,
        &format!("/api/v1/tenant/roles/{role_id}/permissions"),
        Some(TENANT_TOKEN),
        Some(json!({"permission_code": "iam:role:read"})),
        &headers(),
    )
    .await;
    assert_eq!(granted.status, StatusCode::CREATED);
    assert_eq!(granted.json()["data"]["code"], "iam:role:read");
    assert_eq!(
        granted.headers.get(header::LOCATION).unwrap(),
        format!("/api/v1/tenant/roles/{role_id}/permissions/{role_read_id}").as_str()
    );
    let repeated_grant = request(
        &harness.router,
        Method::POST,
        &format!("/api/v1/tenant/roles/{role_id}/permissions"),
        Some(TENANT_TOKEN),
        Some(json!({"permission_code": "iam:role:read"})),
        &headers(),
    )
    .await;
    assert_eq!(repeated_grant.status, StatusCode::CREATED);

    let role_permissions = request(
        &harness.router,
        Method::GET,
        &format!("/api/v1/tenant/roles/{role_id}/permissions"),
        Some(TENANT_TOKEN),
        None,
        &headers(),
    )
    .await;
    assert_eq!(role_permissions.status, StatusCode::OK);
    assert_eq!(role_permissions.json()["data"].as_array().unwrap().len(), 1);
    assert_eq!(role_permissions.json()["data"][0]["code"], "iam:role:read");

    let unknown_permission = request(
        &harness.router,
        Method::POST,
        &format!("/api/v1/tenant/roles/{role_id}/permissions"),
        Some(TENANT_TOKEN),
        Some(json!({"permission_code": "iam:role:invented"})),
        &headers(),
    )
    .await;
    assert_problem(
        &unknown_permission,
        StatusCode::NOT_FOUND,
        "PERMISSION.NOT_FOUND",
    );
    let platform_permission = request(
        &harness.router,
        Method::POST,
        &format!("/api/v1/tenant/roles/{role_id}/permissions"),
        Some(TENANT_TOKEN),
        Some(json!({"permission_code": "platform:tenant:update"})),
        &headers(),
    )
    .await;
    assert_problem(
        &platform_permission,
        StatusCode::UNPROCESSABLE_ENTITY,
        "PERMISSION.NOT_ASSIGNABLE",
    );

    sqlx::query("UPDATE permissions SET status = 'disabled' WHERE code = 'iam:member:read'")
        .execute(&pool)
        .await
        .unwrap();
    let disabled_permission = request(
        &harness.router,
        Method::POST,
        &format!("/api/v1/tenant/roles/{role_id}/permissions"),
        Some(TENANT_TOKEN),
        Some(json!({"permission_code": "iam:member:read"})),
        &headers(),
    )
    .await;
    assert_problem(
        &disabled_permission,
        StatusCode::NOT_FOUND,
        "PERMISSION.NOT_FOUND",
    );
    sqlx::query("UPDATE permissions SET status = 'active' WHERE code = 'iam:member:read'")
        .execute(&pool)
        .await
        .unwrap();

    let system_grant = request(
        &harness.router,
        Method::POST,
        &format!("/api/v1/tenant/roles/{system_role_id}/permissions"),
        Some(TENANT_TOKEN),
        Some(json!({"permission_code": "iam:role:read"})),
        &headers(),
    )
    .await;
    assert_problem(&system_grant, StatusCode::CONFLICT, "ROLE.SYSTEM_PROTECTED");
    let system_revoke = request(
        &harness.router,
        Method::DELETE,
        &format!("/api/v1/tenant/roles/{system_role_id}/permissions/{role_read_id}"),
        Some(TENANT_TOKEN),
        None,
        &headers(),
    )
    .await;
    assert_problem(
        &system_revoke,
        StatusCode::CONFLICT,
        "ROLE.SYSTEM_PROTECTED",
    );

    let revoke = request(
        &harness.router,
        Method::DELETE,
        &format!("/api/v1/tenant/roles/{role_id}/permissions/{role_read_id}"),
        Some(TENANT_TOKEN),
        None,
        &headers(),
    )
    .await;
    assert_no_content(&revoke);
    let repeated_revoke = request(
        &harness.router,
        Method::DELETE,
        &format!("/api/v1/tenant/roles/{role_id}/permissions/{role_read_id}"),
        Some(TENANT_TOKEN),
        None,
        &headers(),
    )
    .await;
    assert_no_content(&repeated_revoke);
    let grant_audits: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit_events \
         WHERE action='role.permission.grant' AND result='success' AND resource_id=$1",
    )
    .bind(role_id.parse::<i64>().unwrap())
    .fetch_one(&pool)
    .await
    .unwrap();
    let revoke_audits: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit_events \
         WHERE action='role.permission.revoke' AND result='success' AND resource_id=$1",
    )
    .bind(role_id.parse::<i64>().unwrap())
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(grant_audits, 1);
    assert_eq!(revoke_audits, 1);

    let member_roles = request(
        &harness.router,
        Method::GET,
        &format!("/api/v1/tenant/members/{}/roles", seed.bob_member.id),
        Some(TENANT_TOKEN),
        None,
        &headers(),
    )
    .await;
    assert_eq!(member_roles.status, StatusCode::OK);
    assert_eq!(member_roles.json()["data"], json!([]));

    let assign = request(
        &harness.router,
        Method::PUT,
        &format!(
            "/api/v1/tenant/members/{}/roles/{role_id}",
            seed.bob_member.id
        ),
        Some(TENANT_TOKEN),
        None,
        &headers(),
    )
    .await;
    assert_no_content(&assign);
    let repeated_assign = request(
        &harness.router,
        Method::PUT,
        &format!(
            "/api/v1/tenant/members/{}/roles/{role_id}",
            seed.bob_member.id
        ),
        Some(TENANT_TOKEN),
        None,
        &headers(),
    )
    .await;
    assert_no_content(&repeated_assign);

    let assigned_roles = request(
        &harness.router,
        Method::GET,
        &format!("/api/v1/tenant/members/{}/roles", seed.bob_member.id),
        Some(TENANT_TOKEN),
        None,
        &headers(),
    )
    .await;
    assert_eq!(assigned_roles.status, StatusCode::OK);
    assert_eq!(assigned_roles.json()["data"].as_array().unwrap().len(), 1);
    assert_eq!(assigned_roles.json()["data"][0]["id"], role_id);

    let cross_member = request(
        &harness.router,
        Method::PUT,
        &format!(
            "/api/v1/tenant/members/{}/roles/{role_id}",
            seed.other_member.id
        ),
        Some(TENANT_TOKEN),
        None,
        &headers(),
    )
    .await;
    assert_problem(&cross_member, StatusCode::NOT_FOUND, "ROLE.NOT_FOUND");
    let cross_role = request(
        &harness.router,
        Method::PUT,
        &format!(
            "/api/v1/tenant/members/{}/roles/{other_role_id}",
            seed.bob_member.id
        ),
        Some(TENANT_TOKEN),
        None,
        &headers(),
    )
    .await;
    assert_problem(&cross_role, StatusCode::NOT_FOUND, "ROLE.NOT_FOUND");

    let in_use = request(
        &harness.router,
        Method::DELETE,
        &format!("/api/v1/tenant/roles/{role_id}?version=2"),
        Some(TENANT_TOKEN),
        None,
        &headers(),
    )
    .await;
    assert_problem(&in_use, StatusCode::CONFLICT, "ROLE.IN_USE");

    let unassign = request(
        &harness.router,
        Method::DELETE,
        &format!(
            "/api/v1/tenant/members/{}/roles/{role_id}",
            seed.bob_member.id
        ),
        Some(TENANT_TOKEN),
        None,
        &headers(),
    )
    .await;
    assert_no_content(&unassign);
    let repeated_unassign = request(
        &harness.router,
        Method::DELETE,
        &format!(
            "/api/v1/tenant/members/{}/roles/{role_id}",
            seed.bob_member.id
        ),
        Some(TENANT_TOKEN),
        None,
        &headers(),
    )
    .await;
    assert_no_content(&repeated_unassign);

    let assign_audits: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit_events \
         WHERE action='role.assign' AND result='success' AND resource_id=$1",
    )
    .bind(role_id.parse::<i64>().unwrap())
    .fetch_one(&pool)
    .await
    .unwrap();
    let unassign_audits: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM audit_events \
         WHERE action='role.unassign' AND result='success' AND resource_id=$1",
    )
    .bind(role_id.parse::<i64>().unwrap())
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(assign_audits, 1);
    assert_eq!(unassign_audits, 1);

    seed.services
        .member
        .update_for_platform(
            seed.tenant_a.id,
            seed.bob_member.id,
            MemberChanges {
                status: Some(MemberStatus::Disabled),
            },
            actor(&ids),
        )
        .await
        .unwrap();
    let disabled_target = request(
        &harness.router,
        Method::PUT,
        &format!(
            "/api/v1/tenant/members/{}/roles/{system_role_id}",
            seed.bob_member.id
        ),
        Some(TENANT_TOKEN),
        None,
        &headers(),
    )
    .await;
    assert_problem(
        &disabled_target,
        StatusCode::UNPROCESSABLE_ENTITY,
        "ROLE.ASSIGNMENT_TARGET_INVALID",
    );

    let missing_version_delete = request(
        &harness.router,
        Method::DELETE,
        &format!("/api/v1/tenant/roles/{role_id}"),
        Some(TENANT_TOKEN),
        None,
        &headers(),
    )
    .await;
    assert_problem(
        &missing_version_delete,
        StatusCode::UNPROCESSABLE_ENTITY,
        "ROLE.VALIDATION_FAILED",
    );
    let stale_delete = request(
        &harness.router,
        Method::DELETE,
        &format!("/api/v1/tenant/roles/{role_id}?version=1"),
        Some(TENANT_TOKEN),
        None,
        &headers(),
    )
    .await;
    assert_problem(
        &stale_delete,
        StatusCode::PRECONDITION_FAILED,
        "ROLE.VERSION_CONFLICT",
    );
    let delete = request(
        &harness.router,
        Method::DELETE,
        &format!("/api/v1/tenant/roles/{role_id}?version=2"),
        Some(TENANT_TOKEN),
        None,
        &headers(),
    )
    .await;
    assert_no_content(&delete);
    let deleted_get = request(
        &harness.router,
        Method::GET,
        &format!("/api/v1/tenant/roles/{role_id}"),
        Some(TENANT_TOKEN),
        None,
        &headers(),
    )
    .await;
    assert_problem(&deleted_get, StatusCode::NOT_FOUND, "ROLE.NOT_FOUND");

    let denied_harness = tenant_member_harness(
        pool.clone(),
        ids.clone(),
        &[],
        seed.operator.id,
        seed.tenant_a.id,
        seed.operator_member.id,
    );
    let denied = request(
        &denied_harness.router,
        Method::POST,
        "/api/v1/tenant/roles",
        Some(TENANT_TOKEN),
        Some(json!({"code": "forbidden", "name": "Forbidden"})),
        &headers(),
    )
    .await;
    assert_problem(&denied, StatusCode::FORBIDDEN, "AUTH.PERMISSION_DENIED");
    let forbidden_count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM roles WHERE code = 'forbidden'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(forbidden_count, 0);
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn platform_authorization_http_contract_uses_explicit_tenant_targets(pool: PgPool) {
    let ids = ids();
    let seed = seed(&pool, &ids).await;
    let harness = platform_harness(pool.clone(), ids.clone(), PLATFORM_PERMISSIONS);
    let tenant_a = seed.tenant_a.id.to_string();
    let tenant_b = seed.tenant_b.id.to_string();

    let resources = request(
        &harness.router,
        Method::GET,
        "/api/v1/platform/resources?page=1&page_size=100",
        Some(PLATFORM_TOKEN),
        None,
        &[],
    )
    .await;
    assert_eq!(resources.status, StatusCode::OK);
    let resources_body = resources.json();
    assert_eq!(resources_body["pagination"]["total"], 10);
    assert!(
        resources_body["data"]
            .as_array()
            .unwrap()
            .iter()
            .any(|resource| resource["code"] == "iam:role" && resource["scope"] == "tenant")
    );
    assert!(
        resources_body["data"]
            .as_array()
            .unwrap()
            .iter()
            .any(|resource| resource["code"] == "platform:role" && resource["scope"] == "platform")
    );

    let platform_resources = request(
        &harness.router,
        Method::GET,
        "/api/v1/platform/resources?scope=platform",
        Some(PLATFORM_TOKEN),
        None,
        &[],
    )
    .await;
    assert_eq!(platform_resources.status, StatusCode::OK);
    assert!(
        platform_resources.json()["data"]
            .as_array()
            .unwrap()
            .iter()
            .all(|resource| resource["scope"] == "platform")
    );
    let invalid_scope = request(
        &harness.router,
        Method::GET,
        "/api/v1/platform/resources?scope=global",
        Some(PLATFORM_TOKEN),
        None,
        &[],
    )
    .await;
    assert_problem(
        &invalid_scope,
        StatusCode::UNPROCESSABLE_ENTITY,
        "CATALOG.VALIDATION_FAILED",
    );

    let platform_permissions = request(
        &harness.router,
        Method::GET,
        "/api/v1/platform/permissions?scope=platform&status=active&page_size=100",
        Some(PLATFORM_TOKEN),
        None,
        &[],
    )
    .await;
    assert_eq!(platform_permissions.status, StatusCode::OK);
    let platform_permission_body = platform_permissions.json();
    assert!(
        platform_permission_body["data"]
            .as_array()
            .unwrap()
            .iter()
            .all(|permission| permission["scope"] == "platform"
                && permission["status"] == "active")
    );
    assert!(
        platform_permission_body["pagination"]["total"]
            .as_u64()
            .unwrap()
            >= 18
    );

    let forbidden_role = request(
        &harness.router,
        Method::POST,
        "/api/v1/platform/roles",
        Some(PLATFORM_TOKEN),
        Some(json!({
            "code": "forged",
            "name": "Forged",
            "tenant_id": tenant_a
        })),
        &[],
    )
    .await;
    assert_problem(
        &forbidden_role,
        StatusCode::BAD_REQUEST,
        "COMMON.BAD_REQUEST",
    );
    let forged_count: i64 = sqlx::query_scalar("SELECT count(*) FROM roles WHERE code = 'forged'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(forged_count, 0);

    let created = request(
        &harness.router,
        Method::POST,
        "/api/v1/platform/roles",
        Some(PLATFORM_TOKEN),
        Some(json!({"code": "operator", "name": "Platform Operator"})),
        &[],
    )
    .await;
    assert_eq!(created.status, StatusCode::CREATED);
    let created_body = created.json();
    assert!(created_body["data"]["tenant_id"].is_null());
    assert_eq!(created_body["data"]["version"], 1);
    let role_id = created_body["data"]["id"].as_str().unwrap().to_owned();

    let conflict = request(
        &harness.router,
        Method::POST,
        "/api/v1/platform/roles",
        Some(PLATFORM_TOKEN),
        Some(json!({"code": "OPERATOR", "name": "Duplicate"})),
        &[],
    )
    .await;
    assert_problem(&conflict, StatusCode::CONFLICT, "ROLE.CODE_CONFLICT");

    let platform_roles = request(
        &harness.router,
        Method::GET,
        "/api/v1/platform/roles?page_size=100",
        Some(PLATFORM_TOKEN),
        None,
        &[],
    )
    .await;
    assert_eq!(platform_roles.status, StatusCode::OK);
    assert!(
        platform_roles.json()["data"]
            .as_array()
            .unwrap()
            .iter()
            .all(|role| role["tenant_id"].is_null())
    );
    assert!(
        platform_roles.json()["data"]
            .as_array()
            .unwrap()
            .iter()
            .any(|role| role["id"] == role_id)
    );

    let updated = request(
        &harness.router,
        Method::PATCH,
        &format!("/api/v1/platform/roles/{role_id}"),
        Some(PLATFORM_TOKEN),
        Some(json!({"description": "Platform operators", "version": 1})),
        &[],
    )
    .await;
    assert_eq!(updated.status, StatusCode::OK);
    assert_eq!(updated.json()["data"]["version"], 2);
    let stale = request(
        &harness.router,
        Method::PATCH,
        &format!("/api/v1/platform/roles/{role_id}"),
        Some(PLATFORM_TOKEN),
        Some(json!({"name": "Stale", "version": 1})),
        &[],
    )
    .await;
    assert_problem(
        &stale,
        StatusCode::PRECONDITION_FAILED,
        "ROLE.VERSION_CONFLICT",
    );

    let grant = request(
        &harness.router,
        Method::POST,
        &format!("/api/v1/platform/roles/{role_id}/permissions"),
        Some(PLATFORM_TOKEN),
        Some(json!({"permission_code": "platform:role:read"})),
        &[],
    )
    .await;
    assert_eq!(grant.status, StatusCode::CREATED);
    let permission_id = grant.json()["data"]["id"].as_str().unwrap().to_owned();
    let wrong_scope = request(
        &harness.router,
        Method::POST,
        &format!("/api/v1/platform/roles/{role_id}/permissions"),
        Some(PLATFORM_TOKEN),
        Some(json!({"permission_code": "iam:role:read"})),
        &[],
    )
    .await;
    assert_problem(
        &wrong_scope,
        StatusCode::UNPROCESSABLE_ENTITY,
        "PERMISSION.NOT_ASSIGNABLE",
    );
    let listed_permissions = request(
        &harness.router,
        Method::GET,
        &format!("/api/v1/platform/roles/{role_id}/permissions"),
        Some(PLATFORM_TOKEN),
        None,
        &[],
    )
    .await;
    assert_eq!(listed_permissions.status, StatusCode::OK);
    assert_eq!(
        listed_permissions.json()["data"].as_array().unwrap().len(),
        1
    );
    let revoke = request(
        &harness.router,
        Method::DELETE,
        &format!("/api/v1/platform/roles/{role_id}/permissions/{permission_id}"),
        Some(PLATFORM_TOKEN),
        None,
        &[],
    )
    .await;
    assert_no_content(&revoke);

    let target_user = create_user(&seed.services, &ids, "platform-target").await;
    let user_roles = request(
        &harness.router,
        Method::GET,
        &format!("/api/v1/platform/users/{}/roles", target_user.id),
        Some(PLATFORM_TOKEN),
        None,
        &[],
    )
    .await;
    assert_eq!(user_roles.status, StatusCode::OK);
    assert_eq!(user_roles.json()["data"], json!([]));

    let assign_user = request(
        &harness.router,
        Method::PUT,
        &format!("/api/v1/platform/users/{}/roles/{role_id}", target_user.id),
        Some(PLATFORM_TOKEN),
        None,
        &[],
    )
    .await;
    assert_no_content(&assign_user);
    let repeated_assign = request(
        &harness.router,
        Method::PUT,
        &format!("/api/v1/platform/users/{}/roles/{role_id}", target_user.id),
        Some(PLATFORM_TOKEN),
        None,
        &[],
    )
    .await;
    assert_no_content(&repeated_assign);
    let assigned = request(
        &harness.router,
        Method::GET,
        &format!("/api/v1/platform/users/{}/roles", target_user.id),
        Some(PLATFORM_TOKEN),
        None,
        &[],
    )
    .await;
    assert_eq!(assigned.status, StatusCode::OK);
    assert_eq!(assigned.json()["data"][0]["id"], role_id);

    seed.services
        .user
        .update(
            target_user.id,
            UserChanges {
                status: Some(UserStatus::Disabled),
                ..Default::default()
            },
            actor(&ids),
        )
        .await
        .unwrap();
    let disabled_user = request(
        &harness.router,
        Method::PUT,
        &format!("/api/v1/platform/users/{}/roles/{role_id}", target_user.id),
        Some(PLATFORM_TOKEN),
        None,
        &[],
    )
    .await;
    assert_problem(
        &disabled_user,
        StatusCode::UNPROCESSABLE_ENTITY,
        "ROLE.ASSIGNMENT_TARGET_INVALID",
    );
    let unassign_user = request(
        &harness.router,
        Method::DELETE,
        &format!("/api/v1/platform/users/{}/roles/{role_id}", target_user.id),
        Some(PLATFORM_TOKEN),
        None,
        &[],
    )
    .await;
    assert_no_content(&unassign_user);
    let repeated_unassign = request(
        &harness.router,
        Method::DELETE,
        &format!("/api/v1/platform/users/{}/roles/{role_id}", target_user.id),
        Some(PLATFORM_TOKEN),
        None,
        &[],
    )
    .await;
    assert_no_content(&repeated_unassign);

    let tenant_harness = tenant_member_harness(
        pool.clone(),
        ids.clone(),
        TENANT_PERMISSIONS,
        seed.operator.id,
        seed.tenant_a.id,
        seed.operator_member.id,
    );
    let tenant_headers = || [("x-tenant-id", tenant_a.as_str())];
    let tenant_role = request(
        &tenant_harness.router,
        Method::POST,
        "/api/v1/tenant/roles",
        Some(TENANT_TOKEN),
        Some(json!({"code": "tenant-member", "name": "Tenant Member"})),
        &tenant_headers(),
    )
    .await;
    assert_eq!(tenant_role.status, StatusCode::CREATED);
    let tenant_role_id = tenant_role.json()["data"]["id"]
        .as_str()
        .unwrap()
        .to_owned();

    let cross_domain_user = request(
        &harness.router,
        Method::PUT,
        &format!(
            "/api/v1/platform/users/{}/roles/{tenant_role_id}",
            target_user.id
        ),
        Some(PLATFORM_TOKEN),
        None,
        &[],
    )
    .await;
    assert_problem(&cross_domain_user, StatusCode::NOT_FOUND, "ROLE.NOT_FOUND");

    let cross_tenant_roles = request(
        &harness.router,
        Method::GET,
        &format!("/api/v1/platform/tenants/{tenant_a}/roles?page_size=100"),
        Some(PLATFORM_TOKEN),
        None,
        &[("x-tenant-id", tenant_b.as_str())],
    )
    .await;
    assert_eq!(cross_tenant_roles.status, StatusCode::OK);
    assert!(
        cross_tenant_roles.json()["data"]
            .as_array()
            .unwrap()
            .iter()
            .all(|role| role["tenant_id"] == tenant_a)
    );
    assert!(
        cross_tenant_roles.json()["data"]
            .as_array()
            .unwrap()
            .iter()
            .any(|role| role["id"] == tenant_role_id)
    );

    let missing_tenant = request(
        &harness.router,
        Method::GET,
        "/api/v1/platform/tenants/9007199254740993/roles",
        Some(PLATFORM_TOKEN),
        None,
        &[],
    )
    .await;
    assert_problem(&missing_tenant, StatusCode::NOT_FOUND, "TENANT.NOT_FOUND");

    let mismatch_member = request(
        &harness.router,
        Method::GET,
        &format!(
            "/api/v1/platform/tenants/{tenant_a}/members/{}/roles",
            seed.other_member.id
        ),
        Some(PLATFORM_TOKEN),
        None,
        &[("x-tenant-id", tenant_b.as_str())],
    )
    .await;
    assert_problem(&mismatch_member, StatusCode::NOT_FOUND, "ROLE.NOT_FOUND");

    let mismatch_role = request(
        &harness.router,
        Method::PUT,
        &format!(
            "/api/v1/platform/tenants/{tenant_b}/members/{}/roles/{tenant_role_id}",
            seed.other_member.id
        ),
        Some(PLATFORM_TOKEN),
        None,
        &[("x-tenant-id", tenant_a.as_str())],
    )
    .await;
    assert_problem(&mismatch_role, StatusCode::NOT_FOUND, "ROLE.NOT_FOUND");

    let assigned_cross = request(
        &harness.router,
        Method::PUT,
        &format!(
            "/api/v1/platform/tenants/{tenant_a}/members/{}/roles/{tenant_role_id}",
            seed.bob_member.id
        ),
        Some(PLATFORM_TOKEN),
        None,
        &[("x-tenant-id", tenant_b.as_str())],
    )
    .await;
    assert_no_content(&assigned_cross);
    let listed_cross = request(
        &harness.router,
        Method::GET,
        &format!(
            "/api/v1/platform/tenants/{tenant_a}/members/{}/roles",
            seed.bob_member.id
        ),
        Some(PLATFORM_TOKEN),
        None,
        &[("x-tenant-id", tenant_b.as_str())],
    )
    .await;
    assert_eq!(listed_cross.status, StatusCode::OK);
    assert_eq!(listed_cross.json()["data"][0]["id"], tenant_role_id);
    let other_tenant_roles = request(
        &harness.router,
        Method::GET,
        &format!(
            "/api/v1/platform/tenants/{tenant_b}/members/{}/roles",
            seed.other_member.id
        ),
        Some(PLATFORM_TOKEN),
        None,
        &[],
    )
    .await;
    assert_eq!(other_tenant_roles.status, StatusCode::OK);
    assert_eq!(other_tenant_roles.json()["data"], json!([]));

    let unassigned_cross = request(
        &harness.router,
        Method::DELETE,
        &format!(
            "/api/v1/platform/tenants/{tenant_a}/members/{}/roles/{tenant_role_id}",
            seed.bob_member.id
        ),
        Some(PLATFORM_TOKEN),
        None,
        &[("x-tenant-id", tenant_b.as_str())],
    )
    .await;
    assert_no_content(&unassigned_cross);

    let system = request(
        &harness.router,
        Method::GET,
        "/api/v1/platform/roles?is_system=true",
        Some(PLATFORM_TOKEN),
        None,
        &[],
    )
    .await;
    assert_eq!(system.status, StatusCode::OK);
    let system_role_id = system.json()["data"][0]["id"].as_str().unwrap().to_owned();
    let system_delete = request(
        &harness.router,
        Method::DELETE,
        &format!("/api/v1/platform/roles/{system_role_id}?version=1"),
        Some(PLATFORM_TOKEN),
        None,
        &[],
    )
    .await;
    assert_problem(
        &system_delete,
        StatusCode::CONFLICT,
        "ROLE.SYSTEM_PROTECTED",
    );

    let read_only = platform_harness(
        pool.clone(),
        ids.clone(),
        &["platform:role:read", "platform:resource:read"],
    );
    let denied = request(
        &read_only.router,
        Method::POST,
        "/api/v1/platform/roles",
        Some(PLATFORM_TOKEN),
        Some(json!({"code": "denied", "name": "Denied"})),
        &[],
    )
    .await;
    assert_problem(&denied, StatusCode::FORBIDDEN, "AUTH.PERMISSION_DENIED");
    let denied_count: i64 = sqlx::query_scalar("SELECT count(*) FROM roles WHERE code = 'denied'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(denied_count, 0);

    let deletable = request(
        &harness.router,
        Method::POST,
        "/api/v1/platform/roles",
        Some(PLATFORM_TOKEN),
        Some(json!({"code": "deletable", "name": "Deletable"})),
        &[],
    )
    .await;
    let deletable_id = deletable.json()["data"]["id"].as_str().unwrap().to_owned();
    let delete = request(
        &harness.router,
        Method::DELETE,
        &format!("/api/v1/platform/roles/{deletable_id}?version=1"),
        Some(PLATFORM_TOKEN),
        None,
        &[],
    )
    .await;
    assert_no_content(&delete);
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn production_tenant_roles_require_explicit_role_permission(pool: PgPool) {
    let ids = ids();
    let seed = seed(&pool, &ids).await;
    let password = "role-reader-login-value-42";
    seed.services
        .credential
        .set_password(
            seed.operator.id,
            SecretString::from(password.to_owned()),
            actor(&ids),
        )
        .await
        .unwrap();

    let production_state = common::state(pool.clone(), ids.clone());
    let production = iam_api::build_router(production_state, HttpOptions::default()).unwrap();
    let login = request(
        &production,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({
            "username": seed.operator.username,
            "password": password
        })),
        &[],
    )
    .await;
    assert_eq!(login.status, StatusCode::OK);
    let access_token = login.json()["data"]["access_token"]
        .as_str()
        .unwrap()
        .to_owned();
    let tenant_header = seed.tenant_a.id.to_string();
    let headers = || [("x-tenant-id", tenant_header.as_str())];

    let denied_before_grant = request(
        &production,
        Method::GET,
        "/api/v1/tenant/roles",
        Some(&access_token),
        None,
        &headers(),
    )
    .await;
    assert_problem(
        &denied_before_grant,
        StatusCode::FORBIDDEN,
        "AUTH.PERMISSION_DENIED",
    );

    let setup = tenant_member_harness(
        pool.clone(),
        ids.clone(),
        TENANT_PERMISSIONS,
        seed.operator.id,
        seed.tenant_a.id,
        seed.operator_member.id,
    );
    let role = request(
        &setup.router,
        Method::POST,
        "/api/v1/tenant/roles",
        Some(TENANT_TOKEN),
        Some(json!({"code": "role-reader", "name": "Role Reader"})),
        &headers(),
    )
    .await;
    assert_eq!(role.status, StatusCode::CREATED);
    let role_id = role.json()["data"]["id"].as_str().unwrap().to_owned();
    let grant = request(
        &setup.router,
        Method::POST,
        &format!("/api/v1/tenant/roles/{role_id}/permissions"),
        Some(TENANT_TOKEN),
        Some(json!({"permission_code": "iam:role:read"})),
        &headers(),
    )
    .await;
    assert_eq!(grant.status, StatusCode::CREATED);
    let assign = request(
        &setup.router,
        Method::PUT,
        &format!(
            "/api/v1/tenant/members/{}/roles/{role_id}",
            seed.operator_member.id
        ),
        Some(TENANT_TOKEN),
        None,
        &headers(),
    )
    .await;
    assert_no_content(&assign);

    let allowed_after_grant = request(
        &production,
        Method::GET,
        "/api/v1/tenant/roles",
        Some(&access_token),
        None,
        &headers(),
    )
    .await;
    assert_eq!(allowed_after_grant.status, StatusCode::OK);
    assert!(
        allowed_after_grant.json()["data"]
            .as_array()
            .unwrap()
            .iter()
            .any(|role| role["id"] == role_id)
    );

    let revoke_assignment = request(
        &setup.router,
        Method::DELETE,
        &format!(
            "/api/v1/tenant/members/{}/roles/{role_id}",
            seed.operator_member.id
        ),
        Some(TENANT_TOKEN),
        None,
        &headers(),
    )
    .await;
    assert_no_content(&revoke_assignment);
    let denied_after_revoke = request(
        &production,
        Method::GET,
        "/api/v1/tenant/roles",
        Some(&access_token),
        None,
        &headers(),
    )
    .await;
    assert_problem(
        &denied_after_revoke,
        StatusCode::FORBIDDEN,
        "AUTH.PERMISSION_DENIED",
    );
}
