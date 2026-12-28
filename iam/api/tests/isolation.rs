use iam_core::{
    IdentityEvidence, Principal, RoutePolicy, Security, SecurityBackend, SecurityError,
    SnowflakeId, TenantContext,
};
use iam_database::{DbError, PgPool};
use iam_http::PageRequest;
use sqlx::{Postgres, QueryBuilder, Row};
struct VerifiedFixture {
    tenant: SnowflakeId,
    member: SnowflakeId,
    user: SnowflakeId,
}
impl SecurityBackend for VerifiedFixture {
    async fn authenticate(&self, _: Option<&str>) -> Result<IdentityEvidence, SecurityError> {
        Ok(IdentityEvidence {
            user_id: self.user,
            session_id: None,
            platform: false,
            internal: false,
        })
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
    sqlx::raw_sql(include_str!("fixtures/tenant-model.sql"))
        .execute(&pool)
        .await
        .unwrap();
    let g = std::sync::Arc::new(iam_core::SnowflakeGenerator::new(22).unwrap());
    let a = g.next_id().unwrap();
    let b = g.next_id().unwrap();
    let role_a = g.next_id().unwrap();
    let role_b = g.next_id().unwrap();
    let member = g.next_id().unwrap();
    sqlx::query("INSERT INTO tenants VALUES($1),($2)")
        .bind(a.get())
        .bind(b.get())
        .execute(&pool)
        .await
        .unwrap();
    for (id, tenant) in [(role_a, a), (role_b, b)] {
        sqlx::query("INSERT INTO roles(id,tenant_id,code,name) VALUES($1,$2,'same','admin')")
            .bind(id.get())
            .bind(tenant.get())
            .execute(&pool)
            .await
            .unwrap();
    }
    sqlx::query("INSERT INTO tenant_members(id,tenant_id) VALUES($1,$2)")
        .bind(member.get())
        .bind(a.get())
        .execute(&pool)
        .await
        .unwrap();
    let verifier = Security::new(VerifiedFixture {
        tenant: a,
        member,
        user: g.next_id().unwrap(),
    });
    let p = verifier
        .verify(RoutePolicy::Tenant, Some("fixture"), Some(a), "read")
        .await
        .unwrap()
        .unwrap();
    let context = p.tenant().unwrap();
    assert!(read(&pool, context, role_b).await.is_none());
    assert_eq!(read(&pool, context, role_a).await.as_deref(), Some("admin"));
    let error =
        sqlx::query("INSERT INTO roles(id,tenant_id,code,name) VALUES($1,$2,'same','duplicate')")
            .bind(g.next_id().unwrap().get())
            .bind(a.get())
            .execute(&pool)
            .await
            .unwrap_err();
    assert_eq!(
        iam_database::map_known_constraints(
            error,
            &[
                ("23505", "roles_tenant_id_code_key", DbError::Conflict),
                (
                    "23503",
                    "member_roles_tenant_id_role_id_fkey",
                    DbError::Reference
                ),
                (
                    "23503",
                    "member_roles_tenant_id_member_id_fkey",
                    DbError::Reference
                ),
            ]
        ),
        DbError::Conflict
    );
    let error =
        sqlx::query("INSERT INTO member_roles(id,tenant_id,member_id,role_id) VALUES($1,$2,$3,$4)")
            .bind(g.next_id().unwrap().get())
            .bind(a.get())
            .bind(member.get())
            .bind(role_b.get())
            .execute(&pool)
            .await
            .unwrap_err();
    assert_eq!(
        iam_database::map_known_constraints(
            error,
            &[
                ("23505", "roles_tenant_id_code_key", DbError::Conflict),
                (
                    "23503",
                    "member_roles_tenant_id_role_id_fkey",
                    DbError::Reference
                ),
                (
                    "23503",
                    "member_roles_tenant_id_member_id_fkey",
                    DbError::Reference
                ),
            ]
        ),
        DbError::Reference
    );
    assert!(
        sqlx::query("INSERT INTO roles(id,tenant_id,code,name) VALUES($1,NULL,'none','none')")
            .bind(g.next_id().unwrap().get())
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
                std::sync::Arc::new(Security::new(iam_core::DenyAll)),
                RoutePolicy::Public,
                "",
            ),
        ),
        g.clone(),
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
        sqlx::query("INSERT INTO roles(id,tenant_id,code,name,created_at) VALUES($1,$2,$3,'tie','2026-01-01T00:00:00Z')").bind(id.get()).bind(context.tenant_id().get()).bind(id.to_string()).execute(&pool).await.unwrap();
    }
    let ties = PageRequest {
        sort: Some("created_at".into()),
        ..Default::default()
    };
    let (data, count) = list(&pool, context, &ties).await;
    assert_eq!(data, vec![first.get(), second.get()]);
    assert_eq!(count, 2);
}
