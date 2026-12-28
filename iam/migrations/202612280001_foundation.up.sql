CREATE TABLE snowflake_workers (
    worker_id SMALLINT PRIMARY KEY CHECK (worker_id BETWEEN 0 AND 1023),
    reserved_until_ms BIGINT NOT NULL CHECK (reserved_until_ms >= 0)
);
-- These are layout slots, not an automatic worker assignment. Every process
-- must explicitly select its unique slot and acquire the advisory lock.
INSERT INTO snowflake_workers (worker_id, reserved_until_ms)
SELECT worker_id, 0 FROM generate_series(0,1023) AS worker_id;
CREATE FUNCTION protect_worker_high_watermark() RETURNS TRIGGER LANGUAGE plpgsql AS $$
BEGIN
    IF NEW.worker_id <> OLD.worker_id OR NEW.reserved_until_ms < OLD.reserved_until_ms THEN
        RAISE EXCEPTION 'worker high watermark cannot decrease';
    END IF;
    RETURN NEW;
END;
$$;
CREATE TRIGGER worker_high_watermark BEFORE UPDATE ON snowflake_workers
FOR EACH ROW EXECUTE FUNCTION protect_worker_high_watermark();
CREATE TABLE audit_events (
    id BIGINT PRIMARY KEY CHECK (id > 0),
    request_id BIGINT NOT NULL CHECK (request_id > 0),
    tenant_id BIGINT CHECK (tenant_id > 0),
    actor_type TEXT NOT NULL CHECK (actor_type IN ('system','platform','tenant')),
    actor_id BIGINT CHECK (actor_id > 0),
    action TEXT NOT NULL,
    resource_type TEXT NOT NULL,
    resource_id BIGINT CHECK (resource_id > 0),
    before_data JSONB,
    after_data JSONB,
    result TEXT NOT NULL CHECK (result IN ('success','failure')),
    failure_reason TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    CHECK (actor_type <> 'tenant' OR tenant_id IS NOT NULL)
);
CREATE INDEX audit_events_tenant_created ON audit_events (tenant_id, created_at, id);
-- Roles are provisioned by deployment, not by the migration engine. Tests may
-- omit them. Runtime may neither remove worker history nor mutate audit facts.
DO $$ BEGIN
 IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname='iam_runtime') THEN
  REVOKE ALL ON snowflake_workers FROM iam_runtime;
  GRANT SELECT,UPDATE(reserved_until_ms) ON snowflake_workers TO iam_runtime;
  REVOKE ALL ON audit_events FROM iam_runtime;
  GRANT SELECT,INSERT ON audit_events TO iam_runtime;
 END IF;
END $$;
