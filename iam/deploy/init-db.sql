\set ON_ERROR_STOP on
\getenv migrator_password IAM_MIGRATOR_PASSWORD
\getenv runtime_password IAM_RUNTIME_PASSWORD
CREATE ROLE iam_migrator LOGIN PASSWORD :'migrator_password';
CREATE ROLE iam_runtime LOGIN PASSWORD :'runtime_password';
REVOKE CREATE ON SCHEMA public FROM PUBLIC;
GRANT USAGE,CREATE ON SCHEMA public TO iam_migrator;
GRANT USAGE ON SCHEMA public TO iam_runtime;
ALTER DEFAULT PRIVILEGES FOR ROLE iam_migrator IN SCHEMA public GRANT SELECT,INSERT,UPDATE,DELETE ON TABLES TO iam_runtime;
