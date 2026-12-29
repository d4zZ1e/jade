#[derive(Clone, Copy)]
pub(crate) struct SystemRoleTemplate {
    pub code: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub permissions: &'static [&'static str],
}

pub(crate) const PLATFORM_ADMIN: SystemRoleTemplate = SystemRoleTemplate {
    code: "platform_admin",
    name: "Platform Administrator",
    description: "Trusted platform administrator role managed by seed.",
    permissions: &[
        "platform:user:read",
        "platform:user:create",
        "platform:user:update",
        "platform:credential:read",
        "platform:credential:write",
        "platform:tenant:read",
        "platform:tenant:create",
        "platform:tenant:update",
        "platform:member:read",
        "platform:member:write",
        "platform:resource:read",
        "platform:permission:read",
        "platform:permission:grant",
        "platform:permission:revoke",
        "platform:role:read",
        "platform:role:create",
        "platform:role:update",
        "platform:role:delete",
        "platform:role:assign",
    ],
};

pub(crate) const TENANT_ADMIN: SystemRoleTemplate = SystemRoleTemplate {
    code: "tenant_admin",
    name: "Tenant Administrator",
    description: "Trusted tenant administrator role managed by seed.",
    permissions: &[
        "iam:member:read",
        "iam:member:write",
        "iam:permission:read",
        "iam:permission:grant",
        "iam:permission:revoke",
        "iam:role:read",
        "iam:role:create",
        "iam:role:update",
        "iam:role:delete",
        "iam:role:assign",
    ],
};

pub(crate) fn validate_template(
    template: &SystemRoleTemplate,
) -> Result<(), crate::role::domain::ValidationIssue> {
    crate::role::domain::normalize_role_code(template.code)?;
    crate::role::domain::normalize_role_name(template.name)?;
    if template.description.trim().is_empty() || template.description.chars().count() > 512 {
        return Err(crate::role::domain::ValidationIssue::new(
            "description",
            "INVALID_DESCRIPTION",
            "System role description must be 1-512 characters",
        ));
    }
    for (index, code) in template.permissions.iter().enumerate() {
        if let Err(issue) = crate::resource::validate_permission_code(code) {
            return Err(crate::role::domain::ValidationIssue::new(
                "permissions",
                &issue.code,
                &issue.message,
            ));
        }
        if template.permissions[..index].contains(code) {
            return Err(crate::role::domain::ValidationIssue::new(
                "permissions",
                "DUPLICATE_TEMPLATE_PERMISSION",
                "System role templates must list each permission once",
            ));
        }
        let is_platform = code.starts_with("platform:");
        let should_be_platform = template.code == PLATFORM_ADMIN.code;
        if is_platform != should_be_platform {
            return Err(crate::role::domain::ValidationIssue::new(
                "permissions",
                "TEMPLATE_SCOPE_MISMATCH",
                "System role templates must use permissions from their own domain scope",
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn system_role_templates_are_explicit_valid_and_scoped() {
        validate_template(&PLATFORM_ADMIN).unwrap();
        validate_template(&TENANT_ADMIN).unwrap();
        assert_eq!(PLATFORM_ADMIN.permissions.len(), 19);
        assert_eq!(TENANT_ADMIN.permissions.len(), 10);
        for template in [PLATFORM_ADMIN, TENANT_ADMIN] {
            let unique: BTreeSet<_> = template.permissions.iter().copied().collect();
            assert_eq!(unique.len(), template.permissions.len());
            assert!(template.permissions.iter().all(|code| !code.contains('*')));
        }
    }
}
