-- Restores schema compatibility only. UUIDv7 request ids cannot be converted
-- back to their original Snowflake numbers; existing rows receive
-- deterministic positive BIGINTs derived from the UUID text, which breaks
-- correlation with earlier request logs. Prefer restoring a backup instead.
ALTER TABLE audit_events
    ALTER COLUMN request_id TYPE BIGINT
    USING ((('x' || substr(md5(request_id::text), 1, 15))::bit(60)::bigint) + 1);

ALTER TABLE audit_events
    ADD CONSTRAINT audit_events_request_id_check CHECK (request_id > 0);
