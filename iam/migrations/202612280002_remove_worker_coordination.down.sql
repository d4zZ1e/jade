-- Restores schema compatibility only. Before restarting an old WorkerGuard
-- binary, restore its high watermarks from a pre-up backup. Zero values below
-- do not recover issuing history. See docs/recovery-plan.md.
CREATE TABLE snowflake_workers (
    worker_id SMALLINT PRIMARY KEY CHECK (worker_id BETWEEN 0 AND 1023),
    reserved_until_ms BIGINT NOT NULL CHECK (reserved_until_ms >= 0)
);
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
DO $$ BEGIN
 IF EXISTS (SELECT 1 FROM pg_roles WHERE rolname='iam_runtime') THEN
  REVOKE ALL ON snowflake_workers FROM iam_runtime;
  GRANT SELECT,UPDATE(reserved_until_ms) ON snowflake_workers TO iam_runtime;
 END IF;
END $$;
