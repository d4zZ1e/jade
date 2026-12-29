ALTER TABLE tenant_members
    ADD CONSTRAINT tenant_members_tenant_id_id_key UNIQUE (tenant_id, id);

CREATE TABLE resources (
    id BIGINT PRIMARY KEY,
    code TEXT NOT NULL,
    name TEXT NOT NULL,
    scope TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'active',
    description TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT resources_id_positive CHECK (id > 0),
    CONSTRAINT resources_code_format CHECK (
        code = btrim(code)
        AND char_length(code) BETWEEN 3 AND 128
        AND code ~ '^[a-z][a-z0-9_-]*:[a-z][a-z0-9_-]*$'
    ),
    CONSTRAINT resources_name_format CHECK (
        name = btrim(name) AND char_length(name) BETWEEN 1 AND 128
    ),
    CONSTRAINT resources_scope_valid CHECK (scope IN ('platform', 'tenant')),
    CONSTRAINT resources_status_valid CHECK (status IN ('active', 'disabled')),
    CONSTRAINT resources_description_format CHECK (
        description IS NULL
        OR (description = btrim(description) AND char_length(description) BETWEEN 1 AND 512)
    ),
    CONSTRAINT resources_code_key UNIQUE (code)
);

CREATE TABLE permissions (
    id BIGINT PRIMARY KEY,
    resource_id BIGINT NOT NULL,
    action TEXT NOT NULL,
    code TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'active',
    description TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT permissions_id_positive CHECK (id > 0),
    CONSTRAINT permissions_resource_id_positive CHECK (resource_id > 0),
    CONSTRAINT permissions_action_format CHECK (
        action = btrim(action)
        AND char_length(action) BETWEEN 1 AND 32
        AND action ~ '^[a-z][a-z0-9_-]*$'
    ),
    CONSTRAINT permissions_code_format CHECK (
        code = btrim(code)
        AND char_length(code) BETWEEN 5 AND 160
        AND code ~ '^[a-z][a-z0-9_-]*:[a-z][a-z0-9_-]*:[a-z][a-z0-9_-]*$'
    ),
    CONSTRAINT permissions_status_valid CHECK (status IN ('active', 'disabled')),
    CONSTRAINT permissions_description_format CHECK (
        description IS NULL
        OR (description = btrim(description) AND char_length(description) BETWEEN 1 AND 512)
    ),
    CONSTRAINT permissions_resource_fkey
        FOREIGN KEY (resource_id) REFERENCES resources (id) ON DELETE RESTRICT,
    CONSTRAINT permissions_resource_action_key UNIQUE (resource_id, action),
    CONSTRAINT permissions_code_key UNIQUE (code)
);

CREATE INDEX permissions_resource_status
    ON permissions (resource_id, status, id);

CREATE TABLE roles (
    id BIGINT PRIMARY KEY,
    tenant_id BIGINT,
    domain TEXT NOT NULL,
    code TEXT NOT NULL,
    name TEXT NOT NULL,
    description TEXT,
    status TEXT NOT NULL DEFAULT 'active',
    is_system BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    version BIGINT NOT NULL DEFAULT 1,
    CONSTRAINT roles_id_positive CHECK (id > 0),
    CONSTRAINT roles_tenant_id_positive CHECK (tenant_id IS NULL OR tenant_id > 0),
    CONSTRAINT roles_domain_matches_tenant CHECK (
        (tenant_id IS NULL AND domain = 'platform')
        OR (tenant_id IS NOT NULL AND domain = 'tenant:' || tenant_id::text)
    ),
    CONSTRAINT roles_code_format CHECK (
        code = btrim(code)
        AND char_length(code) BETWEEN 3 AND 64
        AND code ~ '^[a-z0-9][a-z0-9._-]{2,63}$'
    ),
    CONSTRAINT roles_name_format CHECK (
        name = btrim(name) AND char_length(name) BETWEEN 1 AND 128
    ),
    CONSTRAINT roles_description_format CHECK (
        description IS NULL
        OR (description = btrim(description) AND char_length(description) BETWEEN 1 AND 512)
    ),
    CONSTRAINT roles_status_valid CHECK (status IN ('active', 'disabled')),
    CONSTRAINT roles_version_positive CHECK (version > 0),
    CONSTRAINT roles_tenant_fkey
        FOREIGN KEY (tenant_id) REFERENCES tenants (id) ON DELETE RESTRICT,
    CONSTRAINT roles_domain_code_key UNIQUE (domain, code),
    CONSTRAINT roles_domain_id_key UNIQUE (domain, id),
    CONSTRAINT roles_tenant_id_id_key UNIQUE (tenant_id, id)
);

CREATE INDEX roles_domain_status_id
    ON roles (domain, status, id);

CREATE FUNCTION protect_system_role_delete() RETURNS TRIGGER LANGUAGE plpgsql AS $$
BEGIN
    IF OLD.is_system THEN
        RAISE EXCEPTION 'system roles cannot be deleted';
    END IF;
    RETURN OLD;
END;
$$;

CREATE TRIGGER roles_system_delete_protected
BEFORE DELETE ON roles
FOR EACH ROW EXECUTE FUNCTION protect_system_role_delete();

CREATE TABLE role_permissions (
    id BIGINT PRIMARY KEY,
    tenant_id BIGINT,
    domain TEXT NOT NULL,
    role_id BIGINT NOT NULL,
    permission_id BIGINT NOT NULL,
    granted_by BIGINT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT role_permissions_id_positive CHECK (id > 0),
    CONSTRAINT role_permissions_tenant_id_positive CHECK (tenant_id IS NULL OR tenant_id > 0),
    CONSTRAINT role_permissions_role_id_positive CHECK (role_id > 0),
    CONSTRAINT role_permissions_permission_id_positive CHECK (permission_id > 0),
    CONSTRAINT role_permissions_granted_by_positive CHECK (granted_by > 0),
    CONSTRAINT role_permissions_domain_matches_tenant CHECK (
        (tenant_id IS NULL AND domain = 'platform')
        OR (tenant_id IS NOT NULL AND domain = 'tenant:' || tenant_id::text)
    ),
    CONSTRAINT role_permissions_role_domain_fkey
        FOREIGN KEY (domain, role_id) REFERENCES roles (domain, id) ON DELETE RESTRICT,
    CONSTRAINT role_permissions_role_tenant_fkey
        FOREIGN KEY (tenant_id, role_id) REFERENCES roles (tenant_id, id) ON DELETE RESTRICT,
    CONSTRAINT role_permissions_permission_fkey
        FOREIGN KEY (permission_id) REFERENCES permissions (id) ON DELETE RESTRICT,
    CONSTRAINT role_permissions_grant_key UNIQUE (domain, role_id, permission_id)
);

CREATE INDEX role_permissions_role_id
    ON role_permissions (role_id);

CREATE INDEX role_permissions_permission_id
    ON role_permissions (permission_id);

CREATE TABLE tenant_member_roles (
    id BIGINT PRIMARY KEY,
    tenant_id BIGINT NOT NULL,
    domain TEXT NOT NULL,
    member_id BIGINT NOT NULL,
    role_id BIGINT NOT NULL,
    assigned_by BIGINT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT tenant_member_roles_id_positive CHECK (id > 0),
    CONSTRAINT tenant_member_roles_tenant_id_positive CHECK (tenant_id > 0),
    CONSTRAINT tenant_member_roles_member_id_positive CHECK (member_id > 0),
    CONSTRAINT tenant_member_roles_role_id_positive CHECK (role_id > 0),
    CONSTRAINT tenant_member_roles_assigned_by_positive CHECK (assigned_by > 0),
    CONSTRAINT tenant_member_roles_domain_matches_tenant CHECK (
        domain = 'tenant:' || tenant_id::text
    ),
    CONSTRAINT tenant_member_roles_member_fkey
        FOREIGN KEY (tenant_id, member_id)
        REFERENCES tenant_members (tenant_id, id) ON DELETE RESTRICT,
    CONSTRAINT tenant_member_roles_role_domain_fkey
        FOREIGN KEY (domain, role_id) REFERENCES roles (domain, id) ON DELETE RESTRICT,
    CONSTRAINT tenant_member_roles_role_tenant_fkey
        FOREIGN KEY (tenant_id, role_id) REFERENCES roles (tenant_id, id) ON DELETE RESTRICT,
    CONSTRAINT tenant_member_roles_assign_key UNIQUE (tenant_id, member_id, role_id)
);

CREATE INDEX tenant_member_roles_member
    ON tenant_member_roles (tenant_id, member_id);

CREATE INDEX tenant_member_roles_role
    ON tenant_member_roles (role_id);

CREATE TABLE platform_user_roles (
    id BIGINT PRIMARY KEY,
    user_id BIGINT NOT NULL,
    domain TEXT NOT NULL,
    role_id BIGINT NOT NULL,
    assigned_by BIGINT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT platform_user_roles_id_positive CHECK (id > 0),
    CONSTRAINT platform_user_roles_user_id_positive CHECK (user_id > 0),
    CONSTRAINT platform_user_roles_role_id_positive CHECK (role_id > 0),
    CONSTRAINT platform_user_roles_assigned_by_positive CHECK (assigned_by > 0),
    CONSTRAINT platform_user_roles_domain_platform CHECK (domain = 'platform'),
    CONSTRAINT platform_user_roles_user_fkey
        FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE RESTRICT,
    CONSTRAINT platform_user_roles_role_domain_fkey
        FOREIGN KEY (domain, role_id) REFERENCES roles (domain, id) ON DELETE RESTRICT,
    CONSTRAINT platform_user_roles_assign_key UNIQUE (user_id, role_id)
);

CREATE INDEX platform_user_roles_user
    ON platform_user_roles (user_id);

CREATE INDEX platform_user_roles_role
    ON platform_user_roles (role_id);

DO $$ BEGIN
 IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'iam_runtime') THEN
  REVOKE ALL ON resources, permissions, roles, role_permissions,
      tenant_member_roles, platform_user_roles FROM iam_runtime;
  GRANT SELECT, INSERT ON resources TO iam_runtime;
  GRANT UPDATE (name, description, status, updated_at) ON resources TO iam_runtime;
  GRANT SELECT, INSERT ON permissions TO iam_runtime;
  GRANT UPDATE (description, status, updated_at) ON permissions TO iam_runtime;
  GRANT SELECT, INSERT, DELETE ON roles TO iam_runtime;
  GRANT UPDATE (name, description, status, updated_at, version) ON roles TO iam_runtime;
  GRANT SELECT, INSERT, DELETE ON role_permissions TO iam_runtime;
  GRANT SELECT, INSERT, DELETE ON tenant_member_roles TO iam_runtime;
  GRANT SELECT, INSERT, DELETE ON platform_user_roles TO iam_runtime;
 END IF;
END $$;
