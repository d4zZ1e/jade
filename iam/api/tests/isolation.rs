mod common;

use axum::http::{Method, StatusCode};
use iam_api::{AuditActor, NewMember, NewTenant, NewUser, UserChanges, UserStatus};
use iam_database::{DbError, PgPool, PgPoolOptions};
use iam_http::{HttpOptions, PageRequest};
use iam_http::{
    IdentityEvidence, Principal, RequestId, RoutePolicy, Security, SecurityBackend, SecurityError,
    SnowflakeId, TenantContext,
};
use secrecy::SecretString;
use serde_json::json;
use sqlx::{ConnectOptions, Postgres, QueryBuilder, Row};
use std::io;
use std::sync::{Arc, Mutex};
use tracing::instrument::WithSubscriber;
use tracing_subscriber::fmt::MakeWriter;

#[derive(Clone, Default)]
struct SqlCapture(Arc<Mutex<Vec<u8>>>);

impl SqlCapture {
    fn take(&self) -> String {
        let mut buffer = self.0.lock().unwrap();
        let captured = String::from_utf8_lossy(&buffer).into_owned();
        buffer.clear();
        captured
    }
}

impl<'a> MakeWriter<'a> for SqlCapture {
    type Writer = SqlCapture;

    fn make_writer(&'a self) -> Self::Writer {
        self.clone()
    }
}

impl io::Write for SqlCapture {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn capture_subscriber(capture: &SqlCapture) -> impl tracing::Subscriber + Send + Sync + 'static {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::DEBUG)
        .with_ansi(false)
        .with_writer(capture.clone())
        .finish()
}

async fn captured_request(
    router: &axum::Router,
    capture: &SqlCapture,
    method: Method,
    uri: &str,
    bearer: &str,
    body: Option<serde_json::Value>,
    headers: &[(&str, &str)],
) -> common::TestResponse {
    common::request(router, method, uri, Some(bearer), body, headers)
        .with_subscriber(capture_subscriber(capture))
        .await
}

async fn logging_pool(pool: &PgPool) -> PgPool {
    let options = (*pool.connect_options())
        .clone()
        .log_statements(tracing::log::LevelFilter::Debug);
    PgPoolOptions::new()
        .max_connections(5)
        .connect_with(options)
        .await
        .unwrap()
}

async fn table_counts(pool: &PgPool) -> [i64; 6] {
    [
        sqlx::query_scalar("SELECT count(*) FROM tenants")
            .fetch_one(pool)
            .await
            .unwrap(),
        sqlx::query_scalar("SELECT count(*) FROM tenant_members")
            .fetch_one(pool)
            .await
            .unwrap(),
        sqlx::query_scalar("SELECT count(*) FROM users")
            .fetch_one(pool)
            .await
            .unwrap(),
        sqlx::query_scalar("SELECT count(*) FROM roles")
            .fetch_one(pool)
            .await
            .unwrap(),
        sqlx::query_scalar("SELECT count(*) FROM tenant_member_roles")
            .fetch_one(pool)
            .await
            .unwrap(),
        sqlx::query_scalar("SELECT count(*) FROM audit_events")
            .fetch_one(pool)
            .await
            .unwrap(),
    ]
}

fn assert_error(response: &common::TestResponse, status: StatusCode, code: &str) {
    assert_eq!(response.status, status);
    assert_eq!(response.json()["code"], code);
}
struct VerifiedFixture {
    tenant: SnowflakeId,
    member: SnowflakeId,
    user: SnowflakeId,
}
impl SecurityBackend for VerifiedFixture {
    async fn authenticate(&self, _: Option<&str>) -> Result<IdentityEvidence, SecurityError> {
        Ok(IdentityEvidence {
            user_id: self.user,
            tenant_id: Some(self.tenant),
            internal: false,
        })
    }
    async fn validate_user(&self, _: SnowflakeId) -> Result<(), SecurityError> {
        Ok(())
    }
    async fn platform_access(&self, _: SnowflakeId) -> Result<(), SecurityError> {
        Err(SecurityError::Forbidden)
    }
    async fn membership(
        &self,
        _: SnowflakeId,
        tenant: SnowflakeId,
    ) -> Result<SnowflakeId, SecurityError> {
        if tenant == self.tenant {
            Ok(self.member)
        } else {
            Err(SecurityError::TenantDenied)
        }
    }
    async fn authorize(&self, _: &Principal, _: &str) -> Result<(), SecurityError> {
        Ok(())
    }
}
// The fixture repository has no tenant-free entry point.
async fn read(pool: &PgPool, context: &TenantContext, id: SnowflakeId) -> Option<String> {
    sqlx::query_scalar("SELECT name FROM roles WHERE tenant_id=$1 AND id=$2")
        .bind(context.tenant_id().get())
        .bind(id.get())
        .fetch_optional(pool)
        .await
        .unwrap()
}
async fn list(pool: &PgPool, context: &TenantContext, p: &PageRequest) -> (Vec<i64>, i64) {
    let mut data: QueryBuilder<Postgres> =
        QueryBuilder::new("SELECT id FROM roles WHERE tenant_id=");
    data.push_bind(context.tenant_id().get());
    let mut count: QueryBuilder<Postgres> =
        QueryBuilder::new("SELECT count(*) FROM roles WHERE tenant_id=");
    count.push_bind(context.tenant_id().get());
    data.push(" ORDER BY ");
    for (i, (column, desc)) in p
        .sort_columns(&["created_at", "id", "name"])
        .unwrap()
        .into_iter()
        .enumerate()
    {
        if i > 0 {
            data.push(",");
        }
        data.push(column).push(if desc { " DESC" } else { " ASC" });
    }
    data.push(" LIMIT ")
        .push_bind(i64::from(p.page_size))
        .push(" OFFSET ")
        .push_bind(p.offset(100000).unwrap() as i64);
    (
        data.build_query_scalar().fetch_all(pool).await.unwrap(),
        count.build_query_scalar().fetch_one(pool).await.unwrap(),
    )
}
#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn tenant_matrix_constraints_and_transactions(pool: PgPool) {
    let g = std::sync::Arc::new(iam_http::SnowflakeGenerator::new(22).unwrap());
    let a = g.next_id().unwrap();
    let b = g.next_id().unwrap();
    let role_a = g.next_id().unwrap();
    let role_b = g.next_id().unwrap();
    let member = g.next_id().unwrap();
    let user = g.next_id().unwrap();
    sqlx::query(
        "INSERT INTO tenants(id,code,name) VALUES($1,'tenant-a','Tenant A'),($2,'tenant-b','Tenant B')",
    )
        .bind(a.get())
        .bind(b.get())
        .execute(&pool)
        .await
        .unwrap();
    for (id, tenant) in [(role_a, a), (role_b, b)] {
        sqlx::query(
            "INSERT INTO roles(id,tenant_id,domain,code,name) VALUES($1,$2,$3,'same','admin')",
        )
        .bind(id.get())
        .bind(tenant.get())
        .bind(format!("tenant:{}", tenant.get()))
        .execute(&pool)
        .await
        .unwrap();
    }
    sqlx::query("INSERT INTO tenant_members(id,tenant_id,user_id) VALUES($1,$2,$3)")
        .bind(member.get())
        .bind(a.get())
        .bind(user.get())
        .execute(&pool)
        .await
        .unwrap();
    let verifier = Security::new(VerifiedFixture {
        tenant: a,
        member,
        user,
    });
    let p = verifier
        .verify(RoutePolicy::Tenant, Some("fixture"), "read")
        .await
        .unwrap()
        .unwrap();
    let context = p.tenant().unwrap();
    assert!(read(&pool, context, role_b).await.is_none());
    assert_eq!(read(&pool, context, role_a).await.as_deref(), Some("admin"));
    let error = sqlx::query(
        "INSERT INTO roles(id,tenant_id,domain,code,name) VALUES($1,$2,$3,'same','duplicate')",
    )
    .bind(g.next_id().unwrap().get())
    .bind(a.get())
    .bind(format!("tenant:{}", a.get()))
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(
        iam_database::map_known_constraints(
            error,
            &[
                ("23505", "roles_domain_code_key", DbError::Conflict),
                (
                    "23503",
                    "tenant_member_roles_role_tenant_fkey",
                    DbError::Reference
                ),
                (
                    "23503",
                    "tenant_member_roles_role_domain_fkey",
                    DbError::Reference
                ),
                (
                    "23503",
                    "tenant_member_roles_member_fkey",
                    DbError::Reference
                ),
            ]
        ),
        DbError::Conflict
    );
    let error = sqlx::query(
        "INSERT INTO tenant_member_roles(id,tenant_id,domain,member_id,role_id,assigned_by) \
         VALUES($1,$2,$3,$4,$5,$6)",
    )
    .bind(g.next_id().unwrap().get())
    .bind(a.get())
    .bind(format!("tenant:{}", a.get()))
    .bind(member.get())
    .bind(role_b.get())
    .bind(user.get())
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(
        iam_database::map_known_constraints(
            error,
            &[
                ("23505", "roles_domain_code_key", DbError::Conflict),
                (
                    "23503",
                    "tenant_member_roles_role_tenant_fkey",
                    DbError::Reference
                ),
                (
                    "23503",
                    "tenant_member_roles_role_domain_fkey",
                    DbError::Reference
                ),
                (
                    "23503",
                    "tenant_member_roles_member_fkey",
                    DbError::Reference
                ),
            ]
        ),
        DbError::Reference
    );
    assert!(
        sqlx::query(
            "INSERT INTO roles(id,tenant_id,domain,code,name) \
             VALUES($1,$2,'platform','invalid','Invalid')",
        )
        .bind(g.next_id().unwrap().get())
        .bind(a.get())
        .execute(&pool)
        .await
        .is_err()
    );
    for target in [role_b] {
        let result = sqlx::query(
            "UPDATE roles SET name='forged',updated_at=NOW() WHERE tenant_id=$1 AND id=$2",
        )
        .bind(context.tenant_id().get())
        .bind(target.get())
        .execute(&pool)
        .await
        .unwrap();
        assert_eq!(result.rows_affected(), 0);
        let result = sqlx::query("DELETE FROM roles WHERE tenant_id=$1 AND id=$2")
            .bind(context.tenant_id().get())
            .bind(target.get())
            .execute(&pool)
            .await
            .unwrap();
        assert_eq!(result.rows_affected(), 0);
    }
    let page = PageRequest {
        sort: Some("-created_at".into()),
        ..PageRequest::default()
    };
    let (data, count) = list(&pool, context, &page).await;
    assert_eq!(data, vec![role_a.get()]);
    assert_eq!(count, 1);
    let result = sqlx::query(
        "UPDATE roles SET name='batch',updated_at=NOW() WHERE tenant_id=$1 AND id=ANY($2)",
    )
    .bind(a.get())
    .bind(vec![role_a.get(), role_b.get()])
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(result.rows_affected(), 1);
    assert!(
        sqlx::query("SELECT id FROM roles WHERE id=$1 AND tenant_id=$2")
            .bind(role_b.get())
            .bind(b.get())
            .fetch_one(&pool)
            .await
            .is_ok()
    );
    let before: chrono::DateTime<chrono::Utc> =
        sqlx::query_scalar("SELECT updated_at FROM roles WHERE tenant_id=$1 AND id=$2")
            .bind(a.get())
            .bind(role_a.get())
            .fetch_one(&pool)
            .await
            .unwrap();
    let mut tx = pool.begin().await.unwrap();
    sqlx::query("UPDATE roles SET name='committed',updated_at=NOW() WHERE tenant_id=$1 AND id=$2")
        .bind(a.get())
        .bind(role_a.get())
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    let after = sqlx::query("SELECT updated_at,name FROM roles WHERE tenant_id=$1 AND id=$2")
        .bind(a.get())
        .bind(role_a.get())
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(after.get::<chrono::DateTime<chrono::Utc>, _>("updated_at") >= before);
    {
        let mut tx = pool.begin().await.unwrap();
        sqlx::query("UPDATE roles SET name='rolled back' WHERE tenant_id=$1 AND id=$2")
            .bind(a.get())
            .bind(role_a.get())
            .execute(&mut *tx)
            .await
            .unwrap();
    }
    assert_eq!(
        read(&pool, context, role_a).await.as_deref(),
        Some("committed")
    );
    // Dropping the actual timeout middleware future drops its uncommitted tx.
    let cancel_pool = pool.clone();
    let route = axum::routing::get(move || {
        let pool = cancel_pool.clone();
        async move {
            let mut tx = pool.begin().await.unwrap();
            sqlx::query("UPDATE roles SET name='must rollback' WHERE tenant_id=$1 AND id=$2")
                .bind(a.get())
                .bind(role_a.get())
                .execute(&mut *tx)
                .await
                .unwrap();
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            tx.commit().await.unwrap();
            axum::http::StatusCode::OK
        }
    });
    let router = iam_http::protect(
        iam_http::PolicyRouter::new().route(
            "/cancel",
            iam_http::policy_route(
                route,
                std::sync::Arc::new(Security::new(iam_http::DenyAll)),
                RoutePolicy::Public,
                "",
            ),
        ),
        iam_http::HttpOptions {
            timeout: std::time::Duration::from_millis(10),
            ..Default::default()
        },
    )
    .unwrap();
    let response = tower::ServiceExt::oneshot(
        router,
        axum::http::Request::builder()
            .uri("/cancel")
            .body(axum::body::Body::empty())
            .unwrap(),
    )
    .await
    .unwrap();
    assert_eq!(response.status(), axum::http::StatusCode::GATEWAY_TIMEOUT);
    assert_eq!(
        read(&pool, context, role_a).await.as_deref(),
        Some("committed")
    );
    let result = sqlx::query("DELETE FROM roles WHERE tenant_id=$1 AND id=$2")
        .bind(a.get())
        .bind(role_a.get())
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(result.rows_affected(), 1);
    let first = g.next_id().unwrap();
    let second = g.next_id().unwrap();
    for id in [first, second] {
        sqlx::query(
            "INSERT INTO roles(id,tenant_id,domain,code,name,created_at) \
             VALUES($1,$2,$3,$4,'tie','2026-01-01T00:00:00Z')",
        )
        .bind(id.get())
        .bind(context.tenant_id().get())
        .bind(format!("tenant:{}", context.tenant_id().get()))
        .bind(id.to_string())
        .execute(&pool)
        .await
        .unwrap();
    }
    let ties = PageRequest {
        sort: Some("created_at".into()),
        ..Default::default()
    };
    let (data, count) = list(&pool, context, &ties).await;
    assert_eq!(data, vec![first.get(), second.get()]);
    assert_eq!(count, 2);
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn gate_failures_do_not_read_or_mutate_tenant_business_data(pool: PgPool) {
    let ids = common::ids();
    let application_pool = logging_pool(&pool).await;
    let state = common::state(application_pool.clone(), ids.clone());
    let actor = || AuditActor {
        request_id: RequestId::now_v7(),
        actor_id: ids.next_id().unwrap(),
    };
    let tenant = state
        .services
        .tenant
        .create(
            NewTenant {
                code: "gate.isolation".into(),
                name: "Gate Isolation".into(),
            },
            actor(),
        )
        .await
        .unwrap();
    let user = state
        .services
        .user
        .create(
            NewUser {
                username: "gate.isolation".into(),
                email: "gate.isolation@example.com".into(),
                display_name: None,
            },
            actor(),
        )
        .await
        .unwrap();
    let target = state
        .services
        .user
        .create(
            NewUser {
                username: "gate.target".into(),
                email: "gate.target@example.com".into(),
                display_name: None,
            },
            actor(),
        )
        .await
        .unwrap();
    let member = state
        .services
        .member_commands
        .add_trusted(tenant.id, NewMember { user_id: user.id }, actor())
        .await
        .unwrap();
    let password = "gate-isolation-password";
    state
        .services
        .credential_commands
        .set_password(user.id, SecretString::from(password.to_owned()), actor())
        .await
        .unwrap();
    let role_id = ids.next_id().unwrap();
    sqlx::query(
        "INSERT INTO roles(id, tenant_id, domain, code, name) \
         VALUES($1, $2, $3, 'admin', 'Admin')",
    )
    .bind(role_id.get())
    .bind(tenant.id.get())
    .bind(format!("tenant:{}", tenant.id.get()))
    .execute(&pool)
    .await
    .unwrap();
    let member_role_id = ids.next_id().unwrap();
    sqlx::query(
        "INSERT INTO tenant_member_roles \
             (id, tenant_id, domain, member_id, role_id, assigned_by) \
         VALUES($1, $2, $3, $4, $5, $6)",
    )
    .bind(member_role_id.get())
    .bind(tenant.id.get())
    .bind(format!("tenant:{}", tenant.id.get()))
    .bind(member.id.get())
    .bind(role_id.get())
    .bind(user.id.get())
    .execute(&pool)
    .await
    .unwrap();

    let router = iam_api::build_router(state.clone(), HttpOptions::default()).unwrap();
    let login = common::request(
        &router,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({
            "username": user.username,
            "password": password
        })),
        &[],
    )
    .await;
    assert_eq!(login.status, StatusCode::OK);
    let unscoped_access = login.json()["data"]["access_token"]
        .as_str()
        .unwrap()
        .to_owned();
    let scoped = common::request(
        &router,
        Method::POST,
        "/api/v1/auth/switch-tenant",
        Some(&unscoped_access),
        Some(json!({"tenant_id": tenant.id.to_string()})),
        &[],
    )
    .await;
    assert_eq!(scoped.status, StatusCode::OK);
    let access = scoped.json()["data"]["access_token"]
        .as_str()
        .unwrap()
        .to_owned();
    let tenant_header = tenant.id.to_string();
    let target_header = target.id.to_string();

    state
        .services
        .user
        .update(
            user.id,
            UserChanges {
                status: Some(UserStatus::Disabled),
                ..Default::default()
            },
            actor(),
        )
        .await
        .unwrap();
    let disabled_counts = table_counts(&pool).await;
    let disabled_tenant_updated_at: chrono::DateTime<chrono::Utc> =
        sqlx::query_scalar("SELECT updated_at FROM tenants WHERE id = $1")
            .bind(tenant.id.get())
            .fetch_one(&pool)
            .await
            .unwrap();
    let capture = SqlCapture::default();

    for headers in [
        vec![("x-tenant-id", "not-an-id")],
        vec![("x-tenant-id", "-1")],
        vec![],
    ] {
        let response = captured_request(
            &router,
            &capture,
            Method::GET,
            "/api/v1/tenant/members",
            &access,
            None,
            &headers,
        )
        .await;
        assert_error(&response, StatusCode::FORBIDDEN, "TENANT.ACCESS_DENIED");
        let sql = capture.take();
        assert!(
            sql.contains("FROM users"),
            "expected global user validation query, got: {sql}"
        );
        for table in [
            "FROM tenants",
            "FROM tenant_members",
            "FROM roles",
            "FROM tenant_member_roles",
        ] {
            assert!(
                !sql.contains(table),
                "disabled user request must not read {table}: {sql}"
            );
        }
        for write in ["INSERT INTO", "UPDATE ", "DELETE FROM"] {
            assert!(
                !sql.contains(write),
                "disabled user request must not write via {write}: {sql}"
            );
        }
    }
    assert_eq!(table_counts(&pool).await, disabled_counts);
    assert_eq!(
        sqlx::query_scalar::<_, chrono::DateTime<chrono::Utc>>(
            "SELECT updated_at FROM tenants WHERE id = $1"
        )
        .bind(tenant.id.get())
        .fetch_one(&pool)
        .await
        .unwrap(),
        disabled_tenant_updated_at
    );

    state
        .services
        .user
        .update(
            user.id,
            UserChanges {
                status: Some(UserStatus::Active),
                ..Default::default()
            },
            actor(),
        )
        .await
        .unwrap();
    let authorized_counts = table_counts(&pool).await;
    let authorized_tenant_updated_at: chrono::DateTime<chrono::Utc> =
        sqlx::query_scalar("SELECT updated_at FROM tenants WHERE id = $1")
            .bind(tenant.id.get())
            .fetch_one(&pool)
            .await
            .unwrap();

    let create_response = captured_request(
        &router,
        &capture,
        Method::POST,
        "/api/v1/tenant/members",
        &access,
        Some(json!({"user_id": target_header})),
        &[("x-tenant-id", &tenant_header)],
    )
    .await;
    assert_error(
        &create_response,
        StatusCode::FORBIDDEN,
        "AUTH.PERMISSION_DENIED",
    );
    let create_sql = capture.take();
    assert!(
        create_sql.contains("tenants") && create_sql.contains("tenant_members"),
        "expected tenant/member gate queries, got: {create_sql}"
    );
    // Live authorization reads are gate work, not member-handler work.
    assert!(create_sql.contains("FROM tenant_member_roles"));
    assert!(
        !create_sql.contains("SELECT id, tenant_id, user_id, status"),
        "denied request must not load member-handler rows: {create_sql}"
    );
    for write in ["INSERT INTO", "UPDATE ", "DELETE FROM"] {
        assert!(
            !create_sql.contains(write),
            "authorization denial must not write via {write}: {create_sql}"
        );
    }

    let list_response = captured_request(
        &router,
        &capture,
        Method::GET,
        "/api/v1/tenant/members",
        &access,
        None,
        &[("x-tenant-id", &tenant_header)],
    )
    .await;
    assert_error(
        &list_response,
        StatusCode::FORBIDDEN,
        "AUTH.PERMISSION_DENIED",
    );
    let list_sql = capture.take();
    assert!(
        list_sql.contains("tenants") && list_sql.contains("tenant_members"),
        "expected tenant/member gate queries, got: {list_sql}"
    );
    assert!(list_sql.contains("FROM tenant_member_roles"));
    for fragment in [
        "SELECT count(*) FROM tenant_members",
        "SELECT id, tenant_id, user_id, status",
        "LIMIT",
    ] {
        assert!(
            !list_sql.contains(fragment),
            "authorization denial must not run handler query ({fragment}): {list_sql}"
        );
    }
    for write in ["INSERT INTO", "UPDATE ", "DELETE FROM"] {
        assert!(
            !list_sql.contains(write),
            "authorization denial must not write via {write}: {list_sql}"
        );
    }

    assert_eq!(table_counts(&pool).await, authorized_counts);
    assert_eq!(
        sqlx::query_scalar::<_, chrono::DateTime<chrono::Utc>>(
            "SELECT updated_at FROM tenants WHERE id = $1"
        )
        .bind(tenant.id.get())
        .fetch_one(&pool)
        .await
        .unwrap(),
        authorized_tenant_updated_at
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM tenant_members WHERE tenant_id = $1 AND user_id = $2"
        )
        .bind(tenant.id.get())
        .bind(target.id.get())
        .fetch_one(&pool)
        .await
        .unwrap(),
        0
    );

    drop(router);
    application_pool.close().await;
}

#[sqlx::test(migrator = "iam_database::MIGRATOR")]
async fn tenant_scope_is_bound_to_the_token_and_cannot_cross_tenants(pool: PgPool) {
    let ids = common::ids();
    let state = common::state(pool.clone(), ids.clone());
    let actor = || AuditActor {
        request_id: RequestId::now_v7(),
        actor_id: ids.next_id().unwrap(),
    };
    let tenant_a = state
        .services
        .tenant
        .create(
            NewTenant {
                code: "scope.a".into(),
                name: "Scope A".into(),
            },
            actor(),
        )
        .await
        .unwrap();
    let tenant_b = state
        .services
        .tenant
        .create(
            NewTenant {
                code: "scope.b".into(),
                name: "Scope B".into(),
            },
            actor(),
        )
        .await
        .unwrap();
    let user = state
        .services
        .user
        .create(
            NewUser {
                username: "scope.user".into(),
                email: "scope.user@example.com".into(),
                display_name: None,
            },
            actor(),
        )
        .await
        .unwrap();
    state
        .services
        .member_commands
        .add_trusted(tenant_a.id, NewMember { user_id: user.id }, actor())
        .await
        .unwrap();
    let password = "{{SECRET_c2t0ec41}}";
    state
        .services
        .credential_commands
        .set_password(user.id, SecretString::from(password.to_owned()), actor())
        .await
        .unwrap();
    let router = iam_api::build_router(state.clone(), HttpOptions::default()).unwrap();

    let scoped_login = common::request(
        &router,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({
            "username": user.username,
            "password": password
        })),
        &[],
    )
    .await;
    assert_eq!(scoped_login.status, StatusCode::OK);
    let login_access = scoped_login.json()["data"]["access_token"]
        .as_str()
        .unwrap()
        .to_owned();
    let scoped = common::request(
        &router,
        Method::POST,
        "/api/v1/auth/switch-tenant",
        Some(&login_access),
        Some(json!({"tenant_id": tenant_a.id.to_string()})),
        &[],
    )
    .await;
    assert_eq!(scoped.status, StatusCode::OK);
    let scoped_access = scoped.json()["data"]["access_token"]
        .as_str()
        .unwrap()
        .to_owned();

    let other_scope_login = common::request(
        &router,
        Method::POST,
        "/api/v1/auth/switch-tenant",
        Some(&login_access),
        Some(json!({"tenant_id": tenant_b.id.to_string()})),
        &[],
    )
    .await;
    assert_error(
        &other_scope_login,
        StatusCode::FORBIDDEN,
        "TENANT.ACCESS_DENIED",
    );

    let unscoped_login = common::request(
        &router,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({"username": user.username, "password": password})),
        &[],
    )
    .await;
    assert_eq!(unscoped_login.status, StatusCode::OK);
    let unscoped_access = unscoped_login.json()["data"]["access_token"]
        .as_str()
        .unwrap()
        .to_owned();

    let unscoped_tenant_route = common::request(
        &router,
        Method::GET,
        "/api/v1/tenant/members",
        Some(&unscoped_access),
        None,
        &[("x-tenant-id", &tenant_a.id.to_string())],
    )
    .await;
    assert_error(
        &unscoped_tenant_route,
        StatusCode::UNAUTHORIZED,
        "AUTH.AUTHENTICATION_REQUIRED",
    );

    let scoped_tenant_route = common::request(
        &router,
        Method::GET,
        "/api/v1/tenant/members",
        Some(&scoped_access),
        None,
        &[("x-tenant-id", &tenant_b.id.to_string())],
    )
    .await;
    assert_error(
        &scoped_tenant_route,
        StatusCode::FORBIDDEN,
        "AUTH.PERMISSION_DENIED",
    );

    let members_in_a: i64 =
        sqlx::query_scalar("SELECT count(*) FROM tenant_members WHERE tenant_id=$1 AND user_id=$2")
            .bind(tenant_a.id.get())
            .bind(user.id.get())
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(members_in_a, 1);
    let members_in_b: i64 =
        sqlx::query_scalar("SELECT count(*) FROM tenant_members WHERE tenant_id=$1 AND user_id=$2")
            .bind(tenant_b.id.get())
            .bind(user.id.get())
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(members_in_b, 0);
}
