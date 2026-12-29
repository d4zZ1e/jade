CREATE TABLE owner_only_documents (
    id BIGINT PRIMARY KEY CHECK (id > 0),
    tenant_id BIGINT NOT NULL CHECK (tenant_id > 0),
    owner_id BIGINT NOT NULL CHECK (owner_id > 0),
    name TEXT NOT NULL CHECK (char_length(name) BETWEEN 1 AND 128),
    status TEXT NOT NULL CHECK (status IN ('active', 'deleted')),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX owner_only_documents_scope_idx
    ON owner_only_documents (tenant_id, owner_id, id);
