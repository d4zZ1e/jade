-- Stop services and confirm that deleting tenant membership and tenant data is
-- part of the approved backup and recovery plan before running this rollback.
DROP TABLE tenant_members;
DROP TABLE tenants;
