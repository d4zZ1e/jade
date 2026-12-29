-- Stop services and confirm the backup/recovery plan before rolling back.
-- Authorization rows are deleted; audit history is preserved.
DROP TABLE platform_user_roles;
DROP TABLE tenant_member_roles;
DROP TABLE role_permissions;
DROP TRIGGER IF EXISTS roles_system_delete_protected ON roles;
DROP FUNCTION IF EXISTS protect_system_role_delete();
DROP TABLE roles;
DROP TABLE permissions;
DROP TABLE resources;
ALTER TABLE tenant_members
    DROP CONSTRAINT IF EXISTS tenant_members_tenant_id_id_key;
