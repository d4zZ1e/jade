CREATE TABLE tenants (id BIGINT PRIMARY KEY CHECK(id>0));
CREATE TABLE roles (
 id BIGINT PRIMARY KEY CHECK(id>0), tenant_id BIGINT NOT NULL REFERENCES tenants(id),
 code VARCHAR(64) NOT NULL,name VARCHAR(128) NOT NULL,
 created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
 UNIQUE(tenant_id,code),UNIQUE(tenant_id,id)
);
CREATE TABLE tenant_members (
 id BIGINT PRIMARY KEY CHECK(id>0),tenant_id BIGINT NOT NULL REFERENCES tenants(id),UNIQUE(tenant_id,id)
);
CREATE TABLE member_roles (
 id BIGINT PRIMARY KEY CHECK(id>0),tenant_id BIGINT NOT NULL,
 member_id BIGINT NOT NULL,role_id BIGINT NOT NULL,
 FOREIGN KEY(tenant_id,member_id) REFERENCES tenant_members(tenant_id,id),
 FOREIGN KEY(tenant_id,role_id) REFERENCES roles(tenant_id,id)
);
