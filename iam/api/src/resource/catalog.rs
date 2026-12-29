use super::domain::{ResourceScope, ValidationIssue, permission_code, validate_resource_code};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PermissionDefinition {
    pub resource_code: &'static str,
    pub resource_name: &'static str,
    pub scope: ResourceScope,
    pub resource_description: &'static str,
    pub action: &'static str,
}

impl PermissionDefinition {
    pub(crate) fn code(self) -> Result<String, ValidationIssue> {
        permission_code(self.resource_code, self.action)
    }
}

pub(crate) const PERMISSION_DEFINITIONS: &[PermissionDefinition] = &[
    PermissionDefinition {
        resource_code: "platform:user",
        resource_name: "Platform Users",
        scope: ResourceScope::Platform,
        resource_description: "Platform-wide user account lifecycle management.",
        action: "read",
    },
    PermissionDefinition {
        resource_code: "platform:user",
        resource_name: "Platform Users",
        scope: ResourceScope::Platform,
        resource_description: "Platform-wide user account lifecycle management.",
        action: "create",
    },
    PermissionDefinition {
        resource_code: "platform:user",
        resource_name: "Platform Users",
        scope: ResourceScope::Platform,
        resource_description: "Platform-wide user account lifecycle management.",
        action: "update",
    },
    PermissionDefinition {
        resource_code: "platform:credential",
        resource_name: "User Credentials",
        scope: ResourceScope::Platform,
        resource_description: "Platform-managed user credential lifecycle.",
        action: "read",
    },
    PermissionDefinition {
        resource_code: "platform:credential",
        resource_name: "User Credentials",
        scope: ResourceScope::Platform,
        resource_description: "Platform-managed user credential lifecycle.",
        action: "write",
    },
    PermissionDefinition {
        resource_code: "platform:tenant",
        resource_name: "Tenants",
        scope: ResourceScope::Platform,
        resource_description: "Platform-level tenant lifecycle and administration.",
        action: "read",
    },
    PermissionDefinition {
        resource_code: "platform:tenant",
        resource_name: "Tenants",
        scope: ResourceScope::Platform,
        resource_description: "Platform-level tenant lifecycle and administration.",
        action: "create",
    },
    PermissionDefinition {
        resource_code: "platform:tenant",
        resource_name: "Tenants",
        scope: ResourceScope::Platform,
        resource_description: "Platform-level tenant lifecycle and administration.",
        action: "update",
    },
    PermissionDefinition {
        resource_code: "platform:member",
        resource_name: "Platform Memberships",
        scope: ResourceScope::Platform,
        resource_description: "Platform administration of tenant memberships.",
        action: "read",
    },
    PermissionDefinition {
        resource_code: "platform:member",
        resource_name: "Platform Memberships",
        scope: ResourceScope::Platform,
        resource_description: "Platform administration of tenant memberships.",
        action: "write",
    },
    PermissionDefinition {
        resource_code: "platform:resource",
        resource_name: "Resource Catalog",
        scope: ResourceScope::Platform,
        resource_description: "Read-only platform resource type catalog.",
        action: "read",
    },
    PermissionDefinition {
        resource_code: "platform:permission",
        resource_name: "Platform Permissions",
        scope: ResourceScope::Platform,
        resource_description: "Platform permission catalog and role permission assignment.",
        action: "read",
    },
    PermissionDefinition {
        resource_code: "platform:permission",
        resource_name: "Platform Permissions",
        scope: ResourceScope::Platform,
        resource_description: "Platform permission catalog and role permission assignment.",
        action: "grant",
    },
    PermissionDefinition {
        resource_code: "platform:permission",
        resource_name: "Platform Permissions",
        scope: ResourceScope::Platform,
        resource_description: "Platform permission catalog and role permission assignment.",
        action: "revoke",
    },
    PermissionDefinition {
        resource_code: "platform:role",
        resource_name: "Platform Roles",
        scope: ResourceScope::Platform,
        resource_description: "Platform role definitions and user role assignment.",
        action: "read",
    },
    PermissionDefinition {
        resource_code: "platform:role",
        resource_name: "Platform Roles",
        scope: ResourceScope::Platform,
        resource_description: "Platform role definitions and user role assignment.",
        action: "create",
    },
    PermissionDefinition {
        resource_code: "platform:role",
        resource_name: "Platform Roles",
        scope: ResourceScope::Platform,
        resource_description: "Platform role definitions and user role assignment.",
        action: "update",
    },
    PermissionDefinition {
        resource_code: "platform:role",
        resource_name: "Platform Roles",
        scope: ResourceScope::Platform,
        resource_description: "Platform role definitions and user role assignment.",
        action: "delete",
    },
    PermissionDefinition {
        resource_code: "platform:role",
        resource_name: "Platform Roles",
        scope: ResourceScope::Platform,
        resource_description: "Platform role definitions and user role assignment.",
        action: "assign",
    },
    PermissionDefinition {
        resource_code: "iam:member",
        resource_name: "Tenant Members",
        scope: ResourceScope::Tenant,
        resource_description: "Tenant-scoped membership lifecycle management.",
        action: "read",
    },
    PermissionDefinition {
        resource_code: "iam:member",
        resource_name: "Tenant Members",
        scope: ResourceScope::Tenant,
        resource_description: "Tenant-scoped membership lifecycle management.",
        action: "write",
    },
    PermissionDefinition {
        resource_code: "iam:permission",
        resource_name: "Tenant Permissions",
        scope: ResourceScope::Tenant,
        resource_description: "Tenant permission catalog and role permission assignment.",
        action: "read",
    },
    PermissionDefinition {
        resource_code: "iam:permission",
        resource_name: "Tenant Permissions",
        scope: ResourceScope::Tenant,
        resource_description: "Tenant permission catalog and role permission assignment.",
        action: "grant",
    },
    PermissionDefinition {
        resource_code: "iam:permission",
        resource_name: "Tenant Permissions",
        scope: ResourceScope::Tenant,
        resource_description: "Tenant permission catalog and role permission assignment.",
        action: "revoke",
    },
    PermissionDefinition {
        resource_code: "iam:role",
        resource_name: "Tenant Roles",
        scope: ResourceScope::Tenant,
        resource_description: "Tenant role definitions and member role assignment.",
        action: "read",
    },
    PermissionDefinition {
        resource_code: "iam:role",
        resource_name: "Tenant Roles",
        scope: ResourceScope::Tenant,
        resource_description: "Tenant role definitions and member role assignment.",
        action: "create",
    },
    PermissionDefinition {
        resource_code: "iam:role",
        resource_name: "Tenant Roles",
        scope: ResourceScope::Tenant,
        resource_description: "Tenant role definitions and member role assignment.",
        action: "update",
    },
    PermissionDefinition {
        resource_code: "iam:role",
        resource_name: "Tenant Roles",
        scope: ResourceScope::Tenant,
        resource_description: "Tenant role definitions and member role assignment.",
        action: "delete",
    },
    PermissionDefinition {
        resource_code: "iam:role",
        resource_name: "Tenant Roles",
        scope: ResourceScope::Tenant,
        resource_description: "Tenant role definitions and member role assignment.",
        action: "assign",
    },
];

pub(crate) fn validate_definitions(
    definitions: &[PermissionDefinition],
) -> Result<(), ValidationIssue> {
    for (index, definition) in definitions.iter().copied().enumerate() {
        validate_resource_code(definition.resource_code)?;
        definition.code()?;
        validate_label(
            "resource_name",
            definition.resource_name,
            1,
            128,
            "INVALID_RESOURCE_NAME",
        )?;
        validate_label(
            "resource_description",
            definition.resource_description,
            1,
            512,
            "INVALID_RESOURCE_DESCRIPTION",
        )?;

        let namespace = definition
            .resource_code
            .split_once(':')
            .map(|(namespace, _)| namespace)
            .unwrap_or_default();
        let is_platform_namespace = namespace == "platform";
        if is_platform_namespace != (definition.scope == ResourceScope::Platform) {
            return Err(ValidationIssue::new(
                "scope",
                "RESOURCE_SCOPE_MISMATCH",
                "Platform resources must use the platform namespace and tenant resources must not",
            ));
        }

        for earlier in &definitions[..index] {
            if earlier.resource_code == definition.resource_code
                && (earlier.resource_name != definition.resource_name
                    || earlier.scope != definition.scope
                    || earlier.resource_description != definition.resource_description)
            {
                return Err(ValidationIssue::new(
                    "resource_code",
                    "INCONSISTENT_RESOURCE_DEFINITION",
                    "Rows for the same resource must share name, scope, and description",
                ));
            }
            if earlier.resource_code == definition.resource_code
                && earlier.action == definition.action
            {
                return Err(ValidationIssue::new(
                    "action",
                    "DUPLICATE_PERMISSION_DEFINITION",
                    "Resource and action pairs must be unique",
                ));
            }
        }
    }
    Ok(())
}

fn validate_label(
    field: &str,
    value: &str,
    min: usize,
    max: usize,
    code: &str,
) -> Result<(), ValidationIssue> {
    let length = value.chars().count();
    if value != value.trim() || !(min..=max).contains(&length) {
        return Err(ValidationIssue::new(
            field,
            code,
            "Catalog labels must be trimmed and within the allowed length",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn static_catalog_is_complete_unique_valid_and_scoped() {
        validate_definitions(PERMISSION_DEFINITIONS).unwrap();
        assert_eq!(PERMISSION_DEFINITIONS.len(), 29);

        let resource_codes: std::collections::BTreeSet<_> = PERMISSION_DEFINITIONS
            .iter()
            .map(|definition| definition.resource_code)
            .collect();
        assert_eq!(resource_codes.len(), 10);

        let mut actual: Vec<(String, ResourceScope)> = PERMISSION_DEFINITIONS
            .iter()
            .map(|definition| (definition.code().unwrap(), definition.scope))
            .collect();
        actual.sort_by(|left, right| left.0.cmp(&right.0));

        let mut expected = vec![
            ("iam:member:read", ResourceScope::Tenant),
            ("iam:member:write", ResourceScope::Tenant),
            ("iam:permission:grant", ResourceScope::Tenant),
            ("iam:permission:read", ResourceScope::Tenant),
            ("iam:permission:revoke", ResourceScope::Tenant),
            ("iam:role:assign", ResourceScope::Tenant),
            ("iam:role:create", ResourceScope::Tenant),
            ("iam:role:delete", ResourceScope::Tenant),
            ("iam:role:read", ResourceScope::Tenant),
            ("iam:role:update", ResourceScope::Tenant),
            ("platform:credential:read", ResourceScope::Platform),
            ("platform:credential:write", ResourceScope::Platform),
            ("platform:member:read", ResourceScope::Platform),
            ("platform:member:write", ResourceScope::Platform),
            ("platform:permission:grant", ResourceScope::Platform),
            ("platform:permission:read", ResourceScope::Platform),
            ("platform:permission:revoke", ResourceScope::Platform),
            ("platform:resource:read", ResourceScope::Platform),
            ("platform:role:assign", ResourceScope::Platform),
            ("platform:role:create", ResourceScope::Platform),
            ("platform:role:delete", ResourceScope::Platform),
            ("platform:role:read", ResourceScope::Platform),
            ("platform:role:update", ResourceScope::Platform),
            ("platform:tenant:create", ResourceScope::Platform),
            ("platform:tenant:read", ResourceScope::Platform),
            ("platform:tenant:update", ResourceScope::Platform),
            ("platform:user:create", ResourceScope::Platform),
            ("platform:user:read", ResourceScope::Platform),
            ("platform:user:update", ResourceScope::Platform),
        ];
        expected.sort_by(|left, right| left.0.cmp(right.0));
        let expected: Vec<_> = expected
            .into_iter()
            .map(|(code, scope)| (code.to_owned(), scope))
            .collect();
        assert_eq!(actual, expected);

        for (code, scope) in actual {
            assert!(!code.contains('*'));
            assert_eq!(
                code.starts_with("platform:"),
                scope == ResourceScope::Platform
            );
        }
    }

    #[test]
    fn rejects_duplicate_wildcard_and_scope_drift_definitions() {
        let duplicate = [PERMISSION_DEFINITIONS[0], PERMISSION_DEFINITIONS[0]];
        assert!(validate_definitions(&duplicate).is_err());

        let wildcard = [PermissionDefinition {
            action: "*",
            ..PERMISSION_DEFINITIONS[0]
        }];
        assert!(validate_definitions(&wildcard).is_err());

        let scope_drift = [PermissionDefinition {
            scope: ResourceScope::Tenant,
            ..PERMISSION_DEFINITIONS[0]
        }];
        assert!(validate_definitions(&scope_drift).is_err());
    }
}
