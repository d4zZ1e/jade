CREATE TABLE must_rollback (id BIGINT PRIMARY KEY CHECK (id > 0));
SELECT column_that_does_not_exist FROM must_rollback;
