-- Data version 202701010001: register the tenant overview permission and
-- grant it to every existing tenant_admin system role.
-- Frozen Snowflake allocation: worker 1022 at 2027-01-01T09:55:30.800Z
-- (catalog rows), 09:55:30.801Z (role grants), and 09:55:30.802Z (grant audits).
DO $tenant_overview$
DECLARE
    v_resource_id bigint := 132421436785549312;
    v_permission_id bigint := 132421436785549313;
    v_resource_audit_id bigint := 132421436785549314;
    v_permission_audit_id bigint := 132421436785549315;
    v_resource_request_id uuid := '01a2d0ad-0970-75bb-883d-ad3464856bf7';
    v_permission_request_id uuid := '01a2d0ad-0971-7237-9e97-f07634345726';
    v_grant_ms bigint := 31571730801;
    v_grant_audit_ms bigint := 31571730802;
    v_worker bigint := 1022;
BEGIN
    -- Match catalog -> role lock order and never disable SQLx's migration lock.
    PERFORM pg_advisory_xact_lock(4846247313457235713);
    PERFORM pg_advisory_xact_lock(5931043094905048577);

    IF EXISTS (SELECT 1 FROM resources WHERE code = 'iam:overview')
       OR EXISTS (SELECT 1 FROM permissions WHERE code = 'iam:overview:read') THEN
        RAISE EXCEPTION 'tenant overview catalog conflict (202701010001)'
            USING ERRCODE = 'P1002';
    END IF;

    CREATE TEMP TABLE _overview_grants ON COMMIT DROP AS
    SELECT
        g.*,
        ((v_grant_ms + (g.ordinal - 1) / 4096) << 22)
            | (v_worker << 12)
            | ((g.ordinal - 1) % 4096) AS grant_id,
        ((v_grant_audit_ms + (g.ordinal - 1) / 4096) << 22)
            | (v_worker << 12)
            | ((g.ordinal - 1) % 4096) AS grant_audit_id
    FROM (
        SELECT
            r.id AS role_id,
            r.tenant_id,
            r.domain,
            r.name AS role_name,
            r.version AS role_version,
            row_number() OVER (ORDER BY r.id) AS ordinal
        FROM roles r
        WHERE r.is_system
          AND r.code = 'tenant_admin'
          AND r.tenant_id IS NOT NULL
          AND r.domain = 'tenant:' || r.tenant_id::text
    ) g;

    IF EXISTS (
        WITH candidates AS (
            SELECT v_resource_id AS id
            UNION ALL SELECT v_permission_id
            UNION ALL SELECT v_resource_audit_id
            UNION ALL SELECT v_permission_audit_id
            UNION ALL SELECT grant_id FROM _overview_grants
            UNION ALL SELECT grant_audit_id FROM _overview_grants
        ), occupied AS (
            SELECT id FROM tenants UNION ALL SELECT id FROM users
            UNION ALL SELECT id FROM user_credentials UNION ALL SELECT id FROM tenant_members
            UNION ALL SELECT id FROM resources UNION ALL SELECT id FROM permissions
            UNION ALL SELECT id FROM roles UNION ALL SELECT id FROM role_permissions
            UNION ALL SELECT id FROM platform_user_roles UNION ALL SELECT id FROM tenant_member_roles
            UNION ALL SELECT id FROM audit_events
        )
        SELECT 1 FROM candidates c JOIN occupied o USING (id)
    ) THEN
        RAISE EXCEPTION 'tenant overview identifier conflict (202701010001)'
            USING ERRCODE = 'P1004';
    END IF;

    INSERT INTO resources (id, code, name, scope, description)
    VALUES (
        v_resource_id,
        'iam:overview',
        'Tenant Overview',
        'tenant',
        'Tenant workspace overview and aggregate statistics.'
    );

    INSERT INTO permissions (id, resource_id, action, code)
    VALUES (v_permission_id, v_resource_id, 'read', 'iam:overview:read');

    INSERT INTO audit_events (
        id, request_id, tenant_id, actor_type, action, resource_type,
        resource_id, after_data, result
    )
    VALUES
        (
            v_resource_audit_id,
            v_resource_request_id,
            NULL,
            'system',
            'catalog.resource.sync',
            'resource',
            v_resource_id,
            jsonb_build_object(
                'code', 'iam:overview',
                'name', 'Tenant Overview',
                'status', 'active'
            ),
            'success'
        ),
        (
            v_permission_audit_id,
            v_permission_request_id,
            NULL,
            'system',
            'catalog.permission.sync',
            'permission',
            v_permission_id,
            jsonb_build_object('code', 'iam:overview:read', 'status', 'active'),
            'success'
        );

    WITH inserted AS (
        INSERT INTO role_permissions (
            id, tenant_id, domain, role_id, permission_id, granted_by
        )
        SELECT
            g.grant_id,
            g.tenant_id,
            g.domain,
            g.role_id,
            v_permission_id,
            1
        FROM _overview_grants g
        RETURNING id, tenant_id, domain, role_id, permission_id
    )
    INSERT INTO audit_events (
        id, request_id, tenant_id, actor_type, action, resource_type,
        resource_id, after_data, result
    )
    SELECT
        g.grant_audit_id,
        ('01a2d0ad-0972-7081-aae0-' || lpad(g.ordinal::text, 12, '0'))::uuid,
        i.tenant_id,
        'system',
        'role.permission.grant',
        'role',
        i.role_id,
        jsonb_build_object(
            'code', 'iam:overview:read',
            'name', g.role_name,
            'status', 'active',
            'version', g.role_version
        ),
        'success'
    FROM inserted i
    JOIN _overview_grants g ON g.role_id = i.role_id;
EXCEPTION
    WHEN SQLSTATE 'P1002' OR SQLSTATE 'P1004' THEN RAISE;
    WHEN OTHERS THEN
        RAISE EXCEPTION 'tenant overview permission migration failed (202701010001)';
END;
$tenant_overview$;
