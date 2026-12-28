-- Stop all instances using the old WorkerGuard before applying this migration.
-- Worker uniqueness and safe restart timing now belong to deployment.
DROP TABLE snowflake_workers;
DROP FUNCTION protect_worker_high_watermark();
