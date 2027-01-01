use iam_database::{DbError, MIGRATOR, migrate_down, migrate_up, migration_status, verify_schema};
use sqlx::PgPool;

async fn historical(pool: &PgPool) {
    let mut connection = pool.acquire().await.unwrap().detach();
    MIGRATOR
        .run_direct(Some(202612290001), &mut connection, false)
        .await
        .unwrap();
}

#[sqlx::test(migrations = false)]
async fn security_drift_and_cross_table_id_collisions_are_rejected_without_details(pool: PgPool) {
    historical(&pool).await;
    for fixture in [
        "INSERT INTO resources(id,code,name,scope) VALUES(2001,'platform:user','Old','platform'); INSERT INTO permissions(id,resource_id,action,code,status) VALUES(2002,2001,'read','platform:user:read','disabled');",
        "INSERT INTO resources(id,code,name,scope) VALUES(2001,'platform:tenant','Old','platform'); INSERT INTO permissions(id,resource_id,action,code) VALUES(2002,2001,'read','platform:user:read');",
        "INSERT INTO resources(id,code,name,scope) VALUES(2001,'platform:user','Old','platform'); INSERT INTO permissions(id,resource_id,action,code) VALUES(2002,2001,'write','platform:user:read');",
        "INSERT INTO resources(id,code,name,scope) VALUES(2001,'platform:user','Old','platform'); INSERT INTO permissions(id,resource_id,action,code) VALUES(2002,2001,'read','platform:user:different');",
        "INSERT INTO roles(id,domain,code,name,is_system,status) VALUES(2003,'platform','platform_admin','Old',true,'disabled');",
        "INSERT INTO resources(id,code,name,scope) VALUES(2001,'extra:item','Extra','platform'); INSERT INTO permissions(id,resource_id,action,code) VALUES(2002,2001,'read','extra:item:read'); INSERT INTO roles(id,domain,code,name,is_system) VALUES(2003,'platform','platform_admin','Old',true); INSERT INTO role_permissions(id,domain,role_id,permission_id,granted_by) VALUES(2004,'platform',2003,2002,1);",
    ] {
        let mut tx = pool.begin().await.unwrap();
        sqlx::raw_sql(fixture).execute(&mut *tx).await.unwrap();
        let error = sqlx::raw_sql(include_str!("../../../migrations/initial_data.sql"))
            .execute(&mut *tx)
            .await
            .unwrap_err();
        let message = error.as_database_error().unwrap().message();
        assert!(message.starts_with("initial IAM "));
        assert!(!message.contains("Old"));
        tx.rollback().await.unwrap();
    }
    let mut tx = pool.begin().await.unwrap();
    // A candidate tenant ID occupied in another table is also rejected.
    sqlx::query(
        "INSERT INTO users(id,username,email) VALUES($1,'unrelated','unrelated@example.com')",
    )
    .bind(132036530616135680_i64)
    .execute(&mut *tx)
    .await
    .unwrap();
    let error = sqlx::raw_sql(include_str!("../../../migrations/initial_data.sql"))
        .execute(&mut *tx)
        .await
        .unwrap_err();
    assert_eq!(
        error.as_database_error().unwrap().message(),
        "initial IAM identifier conflict (202612310001)"
    );
    tx.rollback().await.unwrap();
    migrate_up(&pool).await.unwrap();
}

async fn snapshot(pool: &PgPool) -> Vec<String> {
    sqlx::query_scalar("SELECT row_to_json(t)::text FROM (SELECT id, request_id, action, resource_id, after_data FROM audit_events ORDER BY id) t")
        .fetch_all(pool).await.unwrap()
}

#[sqlx::test(migrations = false)]
async fn initialization_is_single_atomic_and_irreversible(pool: PgPool) {
    historical(&pool).await;
    let (a, b) = tokio::join!(migrate_up(&pool), migrate_up(&pool));
    a.unwrap();
    b.unwrap();
    verify_schema(&pool).await.unwrap();
    let status = migration_status(&pool).await.unwrap();
    assert_eq!(status.len(), 8);
    assert!(status.iter().all(|(_, done)| *done));
    assert_eq!(status.last(), Some(&(202701010001, true)));
    let counts: (i64, i64, i64, i64, i64, i64, i64, i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM tenants), (SELECT count(*) FROM users),
         (SELECT count(*) FROM resources), (SELECT count(*) FROM permissions),
         (SELECT count(*) FROM roles), (SELECT count(*) FROM role_permissions),
         (SELECT count(*) FROM platform_user_roles), (SELECT count(*) FROM user_credentials),
         (SELECT count(*) FROM tenant_members), (SELECT count(*) FROM tenant_member_roles)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(counts, (1, 1, 10, 28, 2, 28, 1, 0, 1, 1));
    let subjects: (String,String,String,String,String,String) = sqlx::query_as(
        "SELECT t.code,t.name,t.status,u.username,u.email,u.status FROM tenants t CROSS JOIN users u"
    ).fetch_one(&pool).await.unwrap();
    assert_eq!(
        subjects,
        (
            "default".into(),
            "默认租户".into(),
            "active".into(),
            "platform.admin".into(),
            "platform.admin@iam.invalid".into(),
            "active".into()
        )
    );
    let audits = snapshot(&pool).await;
    assert_eq!(audits.len(), 74);
    migrate_up(&pool).await.unwrap();
    for steps in [1, 7] {
        assert_eq!(migrate_down(&pool, steps).await, Err(DbError::Migration));
        assert_eq!(migration_status(&pool).await.unwrap(), status);
        assert_eq!(snapshot(&pool).await, audits);
    }
    let tables: i64 =
        sqlx::query_scalar("SELECT count(*) FROM pg_tables WHERE schemaname='public'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(tables, 12); // existing eleven IAM tables plus SQLx metadata
    let bad_audits: i64 = sqlx::query_scalar("SELECT count(*) FROM audit_events WHERE actor_type <> 'system' OR actor_id IS NOT NULL OR result <> 'success' OR before_data IS NOT NULL OR after_data::text LIKE '%@%' OR EXISTS (SELECT 1 FROM jsonb_object_keys(after_data) k WHERE k NOT IN ('code','name','status','version'))")
        .fetch_one(&pool).await.unwrap();
    assert_eq!(bad_audits, 0);
}

#[sqlx::test(migrations = false)]
async fn overview_permission_migration_grants_every_existing_tenant_admin(pool: PgPool) {
    historical(&pool).await;
    sqlx::raw_sql(
        "INSERT INTO tenants (id, code, name) VALUES (5001, 'existing', 'Existing Tenant');
         INSERT INTO roles (id, tenant_id, domain, code, name, is_system)
         VALUES (5002, 5001, 'tenant:5001', 'tenant_admin', 'Tenant Administrator', true);",
    )
    .execute(&pool)
    .await
    .unwrap();

    migrate_up(&pool).await.unwrap();
    verify_schema(&pool).await.unwrap();

    let catalog: (i64, i64, String, String, String) = sqlx::query_as(
        "SELECT r.id, p.id, r.name, r.scope, p.code
         FROM permissions p JOIN resources r ON r.id = p.resource_id
         WHERE p.code = 'iam:overview:read'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        catalog,
        (
            132421436785549312,
            132421436785549313,
            "Tenant Overview".into(),
            "tenant".into(),
            "iam:overview:read".into()
        )
    );

    let grants: Vec<(i64, i64, i64, i64)> = sqlx::query_as(
        "SELECT r.tenant_id, r.id, rp.id, p.id
         FROM role_permissions rp
         JOIN roles r ON r.domain = rp.domain AND r.id = rp.role_id
         JOIN permissions p ON p.id = rp.permission_id
         WHERE r.code = 'tenant_admin' AND r.is_system AND p.code = 'iam:overview:read'
         ORDER BY r.tenant_id",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    let default_tenant: i64 = sqlx::query_scalar("SELECT id FROM tenants WHERE code = 'default'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(
        grants,
        vec![
            (5001, 5002, 132421436789743616, 132421436785549313),
            (
                default_tenant,
                132036530616135758,
                132421436789743617,
                132421436785549313
            )
        ]
    );

    let grant_audits: Vec<(i64, i64, i64, String)> = sqlx::query_as(
        "SELECT id, tenant_id, resource_id, request_id::text
         FROM audit_events
         WHERE action = 'role.permission.grant'
           AND actor_type = 'system' AND actor_id IS NULL
           AND result = 'success'
           AND after_data->>'code' = 'iam:overview:read'
         ORDER BY tenant_id",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(
        grant_audits,
        vec![
            (
                132421436793937920,
                5001,
                5002,
                "01a2d0ad-0972-7081-aae0-000000000001".into()
            ),
            (
                132421436793937921,
                default_tenant,
                132036530616135758,
                "01a2d0ad-0972-7081-aae0-000000000002".into()
            )
        ]
    );
    let catalog_audits: Vec<(i64, String, Option<i64>, i64)> = sqlx::query_as(
        "SELECT id, action, tenant_id, resource_id
         FROM audit_events
         WHERE action IN ('catalog.resource.sync', 'catalog.permission.sync')
           AND id >= 132421436785549314
         ORDER BY id",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(
        catalog_audits,
        vec![
            (
                132421436785549314,
                "catalog.resource.sync".into(),
                None,
                132421436785549312
            ),
            (
                132421436785549315,
                "catalog.permission.sync".into(),
                None,
                132421436785549313
            )
        ]
    );
    assert_eq!(snapshot(&pool).await.len(), 75);
}

#[sqlx::test(migrations = false)]
async fn initialization_conflicts_preserve_previous_data(pool: PgPool) {
    historical(&pool).await;
    for statement in [
        "INSERT INTO tenants(id,code,name) VALUES(1001,'default','occupied')",
        "INSERT INTO users(id,username,email) VALUES(1002,'platform.admin','occupied@example.com')",
        "INSERT INTO users(id,username,email) VALUES(1003,'occupied','platform.admin@iam.invalid')",
        "INSERT INTO resources(id,code,name,scope,status) VALUES(1004,'platform:user','Occupied','tenant','active')",
        "INSERT INTO resources(id,code,name,scope,status) VALUES(1005,'platform:user','Occupied','platform','disabled')",
        "INSERT INTO roles(id,domain,code,name) VALUES(1006,'platform','platform_admin','Occupied')",
    ] {
        let mut fixture = pool.begin().await.unwrap();
        sqlx::query(statement).execute(&mut *fixture).await.unwrap();
        fixture.commit().await.unwrap();
        assert_eq!(migrate_up(&pool).await, Err(DbError::Migration));
        assert_eq!(snapshot(&pool).await.len(), 0);
        assert_eq!(
            migration_status(&pool).await.unwrap().last(),
            Some(&(202701010001, false))
        );
        // Remove only this test's occupied fixture, never production migration metadata.
        sqlx::raw_sql(
            "DELETE FROM roles; DELETE FROM resources; DELETE FROM users; DELETE FROM tenants;",
        )
        .execute(&pool)
        .await
        .unwrap();
    }
    migrate_up(&pool).await.unwrap();
}

#[sqlx::test(migrations = false)]
async fn compatible_old_catalog_keeps_real_ids_and_only_audits_inserts(pool: PgPool) {
    historical(&pool).await;
    sqlx::raw_sql("INSERT INTO resources(id,code,name,scope,description) VALUES(1001,'platform:user','Old label','platform','Old description');
        INSERT INTO permissions(id,resource_id,action,code,description) VALUES(1002,1001,'read','platform:user:read','Old permission');
        INSERT INTO roles(id,domain,code,name,is_system) VALUES(1003,'platform','platform_admin','Old administrator',true);
        INSERT INTO role_permissions(id,domain,role_id,permission_id,granted_by) VALUES(1004,'platform',1003,1002,1);")
        .execute(&pool).await.unwrap();
    migrate_up(&pool).await.unwrap();
    let reused: (i64,String,i64,String,i64,String,i64) = sqlx::query_as("SELECT r.id,r.name,p.id,p.description,ro.id,ro.name,rp.id FROM resources r JOIN permissions p ON p.resource_id=r.id JOIN role_permissions rp ON rp.permission_id=p.id JOIN roles ro ON ro.id=rp.role_id WHERE p.code='platform:user:read'")
        .fetch_one(&pool).await.unwrap();
    assert_eq!(
        reused,
        (
            1001,
            "Old label".into(),
            1002,
            "Old permission".into(),
            1003,
            "Old administrator".into(),
            1004
        )
    );
    assert_eq!(snapshot(&pool).await.len(), 70);
    let assigned_role: i64 = sqlx::query_scalar("SELECT role_id FROM platform_user_roles")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(assigned_role, 1003);
}

#[sqlx::test(migrations = false)]
async fn audit_or_relation_fault_rolls_back_entire_data_version_and_allows_retry(pool: PgPool) {
    historical(&pool).await;
    for table in ["role_permissions", "audit_events"] {
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!("CREATE FUNCTION reject_initial_write() RETURNS trigger LANGUAGE plpgsql AS $$ BEGIN RAISE EXCEPTION 'injected'; END $$;
            CREATE TRIGGER reject_initial BEFORE INSERT ON {table} FOR EACH ROW EXECUTE FUNCTION reject_initial_write();")))
            .execute(&pool).await.unwrap();
        assert_eq!(migrate_up(&pool).await, Err(DbError::Migration));
        let total: i64 = sqlx::query_scalar("SELECT (SELECT count(*) FROM resources)+(SELECT count(*) FROM tenants)+(SELECT count(*) FROM users)+(SELECT count(*) FROM roles)+(SELECT count(*) FROM audit_events)")
            .fetch_one(&pool).await.unwrap();
        assert_eq!(total, 0);
        assert_eq!(
            migration_status(&pool).await.unwrap().last(),
            Some(&(202701010001, false))
        );
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
            "DROP TRIGGER reject_initial ON {table}; DROP FUNCTION reject_initial_write();"
        )))
        .execute(&pool)
        .await
        .unwrap();
    }
    migrate_up(&pool).await.unwrap();
    assert_eq!(snapshot(&pool).await.len(), 74);
}

#[sqlx::test(migrations = false)]
async fn legacy_202612290002_seed_is_upgraded_in_place_without_losing_credentials(pool: PgPool) {
    historical(&pool).await;
    sqlx::raw_sql(
        r#"
        INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time)
        VALUES (202612290002, 'initial iam data', true,
                decode('31d55b14760737cceffc353bd13a11c34d658d3af040e9c72a9b44ac37ec0faa961b30950fb07e81fbc6962915111609', 'hex'), 0);
        INSERT INTO tenants (id, code, name)
        VALUES (131330624404320256, 'default', '默认租户');
        INSERT INTO users (id, username, email, display_name)
        VALUES (131330624404320258, 'platform.admin', 'platform.admin@iam.invalid', '平台管理员');
        INSERT INTO user_credentials (id, user_id, credential_type, credential_hash)
        VALUES (131330624404320400, 131330624404320258, 'password',
                '$argon2id$v=19$m=19456,t=2,p=1$c2FsdA$aGFzaA');
        INSERT INTO roles (id, tenant_id, domain, code, name, description, is_system)
        VALUES (131330624404320338, NULL, 'platform', 'platform_admin', 'Platform Administrator', 'legacy', true),
               (131330624404320340, 131330624404320256, 'tenant:131330624404320256', 'tenant_admin', 'Tenant Administrator', 'legacy', true);
        INSERT INTO platform_user_roles (id, user_id, domain, role_id, assigned_by)
        VALUES (131330624404320386, 131330624404320258, 'platform', 131330624404320338, 1);
        INSERT INTO resources (id, code, name, scope, description)
        VALUES (131330624404320266, 'platform:member', 'Platform Memberships', 'platform', 'legacy');
        INSERT INTO permissions (id, resource_id, action, code)
        VALUES (131330624404320296, 131330624404320266, 'read', 'platform:member:read'),
               (131330624404320298, 131330624404320266, 'write', 'platform:member:write');
        INSERT INTO role_permissions (id, tenant_id, domain, role_id, permission_id, granted_by)
        VALUES (131330624404320358, NULL, 'platform', 131330624404320338, 131330624404320296, 1),
               (131330624404320360, NULL, 'platform', 131330624404320338, 131330624404320298, 1);
        INSERT INTO audit_events (id, request_id, actor_type, action, resource_type, after_data, result)
        VALUES (131330624404320402, '01a2c12c-af3e-77d4-b5a5-400389d5cda6', 'system', 'iam.initialize', 'iam',
                '{"version":202612290002,"status":"initialized"}'::jsonb, 'success');
        "#,
    )
    .execute(&pool)
    .await
    .unwrap();

    migrate_up(&pool).await.unwrap();
    verify_schema(&pool).await.unwrap();
    let counts: (i64, i64, i64, i64, i64, i64, i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM tenants), (SELECT count(*) FROM users),
                (SELECT count(*) FROM user_credentials), (SELECT count(*) FROM resources),
                (SELECT count(*) FROM permissions), (SELECT count(*) FROM role_permissions),
                (SELECT count(*) FROM platform_user_roles), (SELECT count(*) FROM tenant_members),
                (SELECT count(*) FROM tenant_member_roles)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(counts, (1, 1, 1, 1, 1, 1, 1, 1, 1));
    let member: (i64, i64, i64, String) = sqlx::query_as(
        "SELECT m.id, m.tenant_id, r.role_id, m.status
         FROM tenant_members m JOIN tenant_member_roles r ON r.member_id = m.id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(
        member,
        (
            132036530616135816,
            131330624404320256,
            131330624404320340,
            "active".into()
        )
    );
    let credential: (i64, String) =
        sqlx::query_as("SELECT id, credential_hash FROM user_credentials")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(
        credential,
        (
            131330624404320400,
            "$argon2id$v=19$m=19456,t=2,p=1$c2FsdA$aGFzaA".into()
        )
    );
    let migrations: i64 = sqlx::query_scalar("SELECT count(*) FROM _sqlx_migrations")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(migrations, 9);
    let actions: Vec<String> = sqlx::query_scalar("SELECT action FROM audit_events ORDER BY id")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(
        actions,
        [
            "iam.initialize",
            "member.create",
            "role.assign",
            "iam.initialize",
            "catalog.resource.sync",
            "catalog.permission.sync",
            "role.permission.grant"
        ]
    );
    let status = migration_status(&pool).await.unwrap();
    assert_eq!(status.len(), 8);
    assert!(status.iter().all(|(_, applied)| *applied));
    assert_eq!(status.last(), Some(&(202701010001, true)));

    migrate_up(&pool).await.unwrap();
    assert_eq!(snapshot(&pool).await.len(), 7);
    assert_eq!(migrate_down(&pool, 1).await, Err(DbError::Migration));
}

#[sqlx::test(migrations = false)]
async fn legacy_upgrade_rejects_obsolete_permission_used_by_custom_role(pool: PgPool) {
    historical(&pool).await;
    sqlx::raw_sql(
        r#"
        INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time)
        VALUES (202612290002, 'initial iam data', true,
                decode('31d55b14760737cceffc353bd13a11c34d658d3af040e9c72a9b44ac37ec0faa961b30950fb07e81fbc6962915111609', 'hex'), 0);
        INSERT INTO tenants (id, code, name) VALUES (131330624404320256, 'default', '默认租户');
        INSERT INTO users (id, username, email) VALUES (131330624404320258, 'platform.admin', 'platform.admin@iam.invalid');
        INSERT INTO roles (id, domain, code, name, is_system)
        VALUES (131330624404320338, 'platform', 'platform_admin', 'Platform Administrator', true),
               (131330624404320340, 'platform', 'custom_role', 'Custom', false);
        INSERT INTO resources (id, code, name, scope) VALUES (131330624404320266, 'platform:member', 'Members', 'platform');
        INSERT INTO permissions (id, resource_id, action, code)
        VALUES (131330624404320296, 131330624404320266, 'read', 'platform:member:read');
        INSERT INTO role_permissions (id, domain, role_id, permission_id, granted_by)
        VALUES (131330624404320358, 'platform', 131330624404320340, 131330624404320296, 1);
        "#,
    )
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(migrate_up(&pool).await, Err(DbError::Migration));
    let remaining: i64 =
        sqlx::query_scalar("SELECT count(*) FROM resources WHERE code = 'platform:member'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(remaining, 1);
    assert_eq!(
        migration_status(&pool).await.unwrap().last(),
        Some(&(202701010001, false))
    );
}

#[sqlx::test(migrations = false)]
async fn unknown_applied_migration_is_rejected_with_legacy_compatibility(pool: PgPool) {
    historical(&pool).await;
    sqlx::query(
        "INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time)
         VALUES (202612290003, 'unknown', true, decode('00', 'hex'), 0)",
    )
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(migrate_up(&pool).await, Err(DbError::Migration));
    assert_eq!(migration_status(&pool).await, Err(DbError::Migration));
}
