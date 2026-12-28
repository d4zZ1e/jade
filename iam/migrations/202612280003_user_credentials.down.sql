-- Stop services and confirm that deleting users and credentials is part of the
-- approved backup/recovery plan before running this destructive rollback.
DROP TABLE user_credentials;
DROP TABLE users;
