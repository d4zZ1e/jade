CREATE TABLE tenants (
    id BIGINT PRIMARY KEY,
    code TEXT NOT NULL,
    name TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'active',
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT tenants_id_positive CHECK (id > 0),
    CONSTRAINT tenants_code_format CHECK (
        code = lower(btrim(code))
        AND char_length(code) BETWEEN 3 AND 64
        AND code ~ '^[a-z0-9][a-z0-9._-]{2,63}$'
    ),
    CONSTRAINT tenants_name_format CHECK (
        name = btrim(name)
        AND char_length(name) BETWEEN 1 AND 128
    ),
    CONSTRAINT tenants_status_valid CHECK (status IN ('active', 'disabled')),
    CONSTRAINT tenants_code_key UNIQUE (code)
);

CREATE TABLE tenant_members (
    id BIGINT PRIMARY KEY,
    tenant_id BIGINT NOT NULL,
    user_id BIGINT NOT NULL,
    status TEXT NOT NULL DEFAULT 'active',
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CONSTRAINT tenant_members_id_positive CHECK (id > 0),
    CONSTRAINT tenant_members_tenant_id_positive CHECK (tenant_id > 0),
    CONSTRAINT tenant_members_user_id_positive CHECK (user_id > 0),
    CONSTRAINT tenant_members_status_valid CHECK (status IN ('active', 'disabled', 'removed')),
    CONSTRAINT tenant_members_tenant_user_key UNIQUE (tenant_id, user_id)
);

CREATE INDEX tenant_members_tenant_status_id
    ON tenant_members (tenant_id, status, id);

-- Members intentionally have no database foreign keys. The application checks
-- tenant and user existence in the same transaction and neither target has a
-- runtime hard-delete path.
DO $$ BEGIN
 IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname = 'iam_runtime') THEN
  REVOKE ALL ON tenants FROM iam_runtime;
  GRANT SELECT, INSERT ON tenants TO iam_runtime;
  GRANT UPDATE (name, status, updated_at) ON tenants TO iam_runtime;
  REVOKE ALL ON tenant_members FROM iam_runtime;
  GRANT SELECT, INSERT ON tenant_members TO iam_runtime;
  GRANT UPDATE (status, updated_at) ON tenant_members TO iam_runtime;
 END IF;
END $$;
