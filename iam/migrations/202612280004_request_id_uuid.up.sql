-- Request correlation identifiers change from Snowflake BIGINT to RFC 9562
-- UUIDv7. Runtime code only writes UUIDv7 values; legacy audit rows keep
-- their grouping through a deterministic UUIDv5-shaped mapping of the old
-- integer so existing append-only audit facts are preserved.
CREATE FUNCTION iam_legacy_request_uuid(value BIGINT) RETURNS UUID
LANGUAGE SQL IMMUTABLE STRICT AS $$
    SELECT (
        substr(d, 1, 8) || '-' || substr(d, 9, 4) || '-' || '5' || substr(d, 14, 3) || '-' ||
        substr('89ab', ((get_byte(decode(substr(d, 17, 2), 'hex'), 0) >> 6) + 1), 1)
            || substr(d, 18, 3) || '-' ||
        substr(d, 21, 12)
    )::uuid
    FROM (SELECT md5('iam:legacy-request-id:' || value::text) AS d) AS digest;
$$;

ALTER TABLE audit_events DROP CONSTRAINT audit_events_request_id_check;
ALTER TABLE audit_events
    ALTER COLUMN request_id TYPE UUID
    USING iam_legacy_request_uuid(request_id);

DROP FUNCTION iam_legacy_request_uuid(BIGINT);
