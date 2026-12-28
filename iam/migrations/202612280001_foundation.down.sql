-- STOP every issuing process before this operation. Preserve worker high water
-- marks outside this database before rollback; see docs/database.md.
DROP TABLE audit_events;
DROP TABLE snowflake_workers;
DROP FUNCTION protect_worker_high_watermark();
