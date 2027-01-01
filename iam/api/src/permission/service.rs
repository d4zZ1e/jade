use super::model::RBAC_WITH_DOMAINS_MODEL;
use casbin::{CoreApi, DefaultModel, Enforcer, MemoryAdapter, MgmtApi};
use iam_database::{PgConnection, PgPool};
use iam_http::{Principal, PrincipalScope, SecurityError, SnowflakeId};
use sqlx::FromRow;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnershipRule {
    TenantWide,
    OwnerOnly,
}

#[derive(Clone)]
pub struct AuthorizationService {
    pool: PgPool,
}

impl AuthorizationService {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub fn ensure_ownership(
        &self,
        principal: &Principal,
        target_tenant_id: SnowflakeId,
        owner_id: Option<SnowflakeId>,
        rule: OwnershipRule,
    ) -> Result<(), SecurityError> {
        match principal.scope() {
            PrincipalScope::Tenant => {
                let context = principal.tenant().ok_or(SecurityError::Forbidden)?;
                if context.tenant_id() != target_tenant_id {
                    return Err(SecurityError::Forbidden);
                }
            }
            PrincipalScope::Platform | PrincipalScope::Authenticated | PrincipalScope::Internal => {
                return Err(SecurityError::Forbidden);
            }
        }
        if rule == OwnershipRule::OwnerOnly && owner_id != Some(principal.identity().user_id()) {
            return Err(SecurityError::Forbidden);
        }
        Ok(())
    }

    pub async fn authorize(
        &self,
        principal: &Principal,
        permission_code: &str,
    ) -> Result<(), SecurityError> {
        match self.evaluate(principal, permission_code).await {
            Ok(true) => Ok(()),
            Ok(false) | Err(()) => Err(SecurityError::Forbidden),
        }
    }

    async fn evaluate(&self, principal: &Principal, permission_code: &str) -> Result<bool, ()> {
        let (domain, expected_scope, subject, tenant_scope) = match principal.scope() {
            PrincipalScope::Platform => (
                "platform".to_owned(),
                "platform",
                subject(principal.identity().user_id()),
                None,
            ),
            PrincipalScope::Tenant => {
                let context = principal.tenant().ok_or(())?;
                (
                    format!("tenant:{}", context.tenant_id().get()),
                    "tenant",
                    subject(principal.identity().user_id()),
                    Some((context.tenant_id(), context.member_id())),
                )
            }
            PrincipalScope::Authenticated | PrincipalScope::Internal => return Ok(false),
        };

        let mut tx = self.pool.begin().await.map_err(|_| ())?;
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ, READ ONLY")
            .execute(&mut *tx)
            .await
            .map_err(|_| ())?;
        let permission = active_permission(&mut tx, permission_code)
            .await
            .map_err(|_| ())?
            .ok_or(())?;
        if permission.scope != expected_scope {
            return Ok(false);
        }
        let role_ids = match principal.scope() {
            PrincipalScope::Platform => {
                active_role_ids_for_platform_user(&mut tx, principal.identity().user_id())
                    .await
                    .map_err(|_| ())?
            }
            PrincipalScope::Tenant => {
                let (tenant_id, member_id) = tenant_scope.ok_or(())?;
                active_role_ids_for_member(&mut tx, tenant_id, member_id)
                    .await
                    .map_err(|_| ())?
            }
            _ => return Ok(false),
        };
        let policies = active_policies(&mut tx, &domain).await.map_err(|_| ())?;
        tx.commit().await.map_err(|_| ())?;

        evaluate_snapshot(
            &subject,
            &domain,
            &role_ids,
            &policies,
            &permission.resource_code,
            &permission.action,
        )
        .await
        .map_err(|_| ())
    }
}

/// Effective permission codes of the platform workspace for an active user.
/// Mirrors `AuthorizationService::evaluate`: only active role assignments,
/// active roles, active granted permissions and active in-scope resources count.
pub(crate) async fn platform_permission_codes(
    connection: &mut PgConnection,
    user_id: SnowflakeId,
) -> Result<Vec<String>, sqlx::Error> {
    let rows: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT p.code \
         FROM platform_user_roles pur \
         JOIN users u ON u.id = pur.user_id \
         JOIN roles ro ON ro.id = pur.role_id AND ro.domain = pur.domain \
         JOIN role_permissions rp ON rp.domain = ro.domain AND rp.role_id = ro.id \
         JOIN permissions p ON p.id = rp.permission_id \
         JOIN resources r ON r.id = p.resource_id \
         WHERE pur.user_id = $1 \
           AND pur.domain = 'platform' \
           AND u.status = 'active' \
           AND ro.status = 'active' \
           AND p.status = 'active' \
           AND r.status = 'active' \
           AND r.scope = 'platform' \
         ORDER BY p.code",
    )
    .bind(user_id.get())
    .fetch_all(&mut *connection)
    .await?;
    Ok(rows)
}

/// Effective permission codes of a tenant workspace for an active member.
/// Platform-scope permissions never leak into the tenant domain.
pub(crate) async fn tenant_permission_codes(
    connection: &mut PgConnection,
    tenant_id: SnowflakeId,
    member_id: SnowflakeId,
) -> Result<Vec<String>, sqlx::Error> {
    let rows: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT p.code \
         FROM tenant_member_roles tmr \
         JOIN tenant_members tm ON tm.id = tmr.member_id AND tm.tenant_id = tmr.tenant_id \
         JOIN users u ON u.id = tm.user_id \
         JOIN tenants t ON t.id = tm.tenant_id \
         JOIN roles ro ON ro.id = tmr.role_id AND ro.domain = tmr.domain \
         JOIN role_permissions rp ON rp.domain = ro.domain AND rp.role_id = ro.id \
         JOIN permissions p ON p.id = rp.permission_id \
         JOIN resources r ON r.id = p.resource_id \
         WHERE tmr.tenant_id = $1 AND tmr.member_id = $2 \
           AND tm.status = 'active' \
           AND u.status = 'active' \
           AND t.status = 'active' \
           AND ro.status = 'active' \
           AND p.status = 'active' \
           AND r.status = 'active' \
           AND r.scope = 'tenant' \
         ORDER BY p.code",
    )
    .bind(tenant_id.get())
    .bind(member_id.get())
    .fetch_all(&mut *connection)
    .await?;
    Ok(rows)
}

#[derive(FromRow)]
struct PermissionSnapshot {
    resource_code: String,
    scope: String,
    action: String,
}

#[derive(FromRow)]
struct PolicySnapshot {
    domain: String,
    role_id: i64,
    resource_code: String,
    action: String,
}

#[derive(Clone, Debug)]
struct SnapshotPolicy {
    domain: String,
    role_id: SnowflakeId,
    resource_code: String,
    action: String,
}

async fn active_permission(
    connection: &mut PgConnection,
    permission_code: &str,
) -> Result<Option<PermissionSnapshot>, sqlx::Error> {
    sqlx::query_as::<_, PermissionSnapshot>(
        "SELECT r.code AS resource_code, r.scope, p.action \
         FROM permissions p \
         JOIN resources r ON r.id = p.resource_id \
         WHERE p.code = $1 AND p.status = 'active' AND r.status = 'active'",
    )
    .bind(permission_code)
    .fetch_optional(&mut *connection)
    .await
}

async fn active_role_ids_for_platform_user(
    connection: &mut PgConnection,
    user_id: SnowflakeId,
) -> Result<Vec<SnowflakeId>, sqlx::Error> {
    let rows: Vec<i64> = sqlx::query_scalar(
        "SELECT r.id FROM platform_user_roles pur \
         JOIN roles r ON r.id = pur.role_id AND r.domain = pur.domain \
         JOIN users u ON u.id = pur.user_id \
         WHERE pur.user_id = $1 AND pur.domain = 'platform' \
           AND r.status = 'active' AND u.status = 'active' \
         ORDER BY r.id",
    )
    .bind(user_id.get())
    .fetch_all(&mut *connection)
    .await?;
    rows.into_iter()
        .map(|id| {
            SnowflakeId::try_from(id).map_err(|_| sqlx::Error::Decode("invalid role id".into()))
        })
        .collect()
}

async fn active_role_ids_for_member(
    connection: &mut PgConnection,
    tenant_id: SnowflakeId,
    member_id: SnowflakeId,
) -> Result<Vec<SnowflakeId>, sqlx::Error> {
    let rows: Vec<i64> = sqlx::query_scalar(
        "SELECT r.id FROM tenant_member_roles tmr \
         JOIN roles r ON r.id = tmr.role_id AND r.domain = tmr.domain \
         JOIN tenant_members tm ON tm.id = tmr.member_id AND tm.tenant_id = tmr.tenant_id \
         JOIN users u ON u.id = tm.user_id \
         JOIN tenants t ON t.id = tm.tenant_id \
         WHERE tmr.tenant_id = $1 AND tmr.member_id = $2 \
           AND r.status = 'active' AND tm.status = 'active' \
           AND u.status = 'active' AND t.status = 'active' \
         ORDER BY r.id",
    )
    .bind(tenant_id.get())
    .bind(member_id.get())
    .fetch_all(&mut *connection)
    .await?;
    rows.into_iter()
        .map(|id| {
            SnowflakeId::try_from(id).map_err(|_| sqlx::Error::Decode("invalid role id".into()))
        })
        .collect()
}

async fn active_policies(
    connection: &mut PgConnection,
    domain: &str,
) -> Result<Vec<SnapshotPolicy>, sqlx::Error> {
    let rows = sqlx::query_as::<_, PolicySnapshot>(
        "SELECT rp.domain, rp.role_id, r.code AS resource_code, p.action \
         FROM role_permissions rp \
         JOIN roles ro ON ro.id = rp.role_id AND ro.domain = rp.domain \
         JOIN permissions p ON p.id = rp.permission_id \
         JOIN resources r ON r.id = p.resource_id \
         WHERE rp.domain = $1 AND ro.status = 'active' \
           AND p.status = 'active' AND r.status = 'active' \
           AND r.scope = CASE WHEN $1 = 'platform' THEN 'platform' ELSE 'tenant' END \
         ORDER BY rp.role_id, p.id",
    )
    .bind(domain)
    .fetch_all(&mut *connection)
    .await?;
    rows.into_iter()
        .map(|row| {
            Ok(SnapshotPolicy {
                domain: row.domain,
                role_id: SnowflakeId::try_from(row.role_id)
                    .map_err(|_| sqlx::Error::Decode("invalid role id".into()))?,
                resource_code: row.resource_code,
                action: row.action,
            })
        })
        .collect()
}

fn subject(user_id: SnowflakeId) -> String {
    format!("user:{}", user_id.get())
}

fn role_subject(role_id: SnowflakeId) -> String {
    format!("role:{}", role_id.get())
}

async fn evaluate_snapshot(
    subject: &str,
    domain: &str,
    role_ids: &[SnowflakeId],
    policies: &[SnapshotPolicy],
    resource_code: &str,
    action: &str,
) -> casbin::Result<bool> {
    let model = DefaultModel::from_str(RBAC_WITH_DOMAINS_MODEL).await?;
    let mut enforcer = Enforcer::new(model, MemoryAdapter::default()).await?;
    for role_id in role_ids {
        enforcer
            .add_grouping_policy(vec![
                subject.to_owned(),
                role_subject(*role_id),
                domain.to_owned(),
            ])
            .await?;
    }
    for policy in policies {
        enforcer
            .add_policy(vec![
                role_subject(policy.role_id),
                policy.domain.clone(),
                policy.resource_code.clone(),
                policy.action.clone(),
            ])
            .await?;
    }
    enforcer.enforce((subject, domain, resource_code, action))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AuditService, CatalogService, RoleService};
    use iam_database::{PgPool, PgPoolOptions};
    use iam_http::{IdentityEvidence, RequestId, RoutePolicy, Security, SecurityBackend};
    use std::sync::Arc;
    use std::time::Duration;

    fn role_id(value: i64) -> SnowflakeId {
        SnowflakeId::try_from(value).unwrap()
    }

    fn policy(role: i64, domain: &str, resource_code: &str, action: &str) -> SnapshotPolicy {
        SnapshotPolicy {
            domain: domain.into(),
            role_id: role_id(role),
            resource_code: resource_code.into(),
            action: action.into(),
        }
    }

    struct PrincipalBackend {
        user_id: SnowflakeId,
        tenant_id: Option<SnowflakeId>,
        member_id: SnowflakeId,
        platform: bool,
    }

    impl SecurityBackend for PrincipalBackend {
        async fn authenticate(
            &self,
            token: Option<&str>,
        ) -> Result<IdentityEvidence, SecurityError> {
            if token != Some("verified") {
                return Err(SecurityError::Unauthorized);
            }
            Ok(IdentityEvidence {
                user_id: self.user_id,
                tenant_id: self.tenant_id,
                internal: false,
            })
        }

        async fn validate_user(&self, _: SnowflakeId) -> Result<(), SecurityError> {
            Ok(())
        }

        async fn platform_access(&self, _: SnowflakeId) -> Result<(), SecurityError> {
            if self.platform {
                Ok(())
            } else {
                Err(SecurityError::Forbidden)
            }
        }

        async fn membership(
            &self,
            _: SnowflakeId,
            _: SnowflakeId,
        ) -> Result<SnowflakeId, SecurityError> {
            Ok(self.member_id)
        }

        async fn authorize(&self, _: &Principal, _: &str) -> Result<(), SecurityError> {
            Ok(())
        }
    }

    async fn principal(
        scope: PrincipalScope,
        tenant_id: Option<i64>,
        user_id: i64,
        member_id: i64,
    ) -> Principal {
        let security = Security::new(PrincipalBackend {
            user_id: role_id(user_id),
            tenant_id: tenant_id.map(role_id),
            member_id: role_id(member_id),
            platform: scope == PrincipalScope::Platform,
        });
        let policy = match scope {
            PrincipalScope::Platform => RoutePolicy::Platform,
            PrincipalScope::Tenant => RoutePolicy::Tenant,
            _ => RoutePolicy::Authenticated,
        };
        security
            .establish(policy, Some("verified"))
            .await
            .unwrap()
            .unwrap()
    }

    fn services(pool: PgPool) -> (CatalogService, RoleService, AuthorizationService) {
        let ids = Arc::new(iam_http::SnowflakeGenerator::new(53).unwrap());
        let audit = AuditService::new(pool.clone());
        let catalog = CatalogService::new(pool.clone(), ids.clone(), audit.clone());
        let roles = RoleService::new(pool.clone(), ids, audit);
        let authorization = AuthorizationService::new(pool);
        (catalog, roles, authorization)
    }

    async fn seed_principals(pool: &PgPool) {
        sqlx::query(
            "INSERT INTO tenants (id, code, name) VALUES \
             (1, 'authz-a', 'Authz A'), (2, 'authz-b', 'Authz B')",
        )
        .execute(pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO users (id, username, email, status) VALUES \
             (10, 'authz.user', 'authz.user@example.com', 'active'), \
             (30, 'authz.platform', 'authz.platform@example.com', 'active')",
        )
        .execute(pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO tenant_members (id, tenant_id, user_id) VALUES \
             (100, 1, 10), (101, 2, 10)",
        )
        .execute(pool)
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn casbin_snapshot_unions_permissions_and_default_denies() {
        let roles = vec![role_id(1), role_id(2)];
        let policies = vec![
            policy(1, "tenant:1", "iam:role", "read"),
            policy(2, "tenant:1", "iam:role", "create"),
        ];
        assert!(
            evaluate_snapshot("user:10", "tenant:1", &roles, &policies, "iam:role", "read",)
                .await
                .unwrap()
        );
        assert!(
            evaluate_snapshot(
                "user:10", "tenant:1", &roles, &policies, "iam:role", "create",
            )
            .await
            .unwrap()
        );
        assert!(
            !evaluate_snapshot(
                "user:10", "tenant:1", &roles, &policies, "iam:role", "delete",
            )
            .await
            .unwrap()
        );
        assert!(
            !evaluate_snapshot("user:10", "tenant:1", &[], &policies, "iam:role", "read",)
                .await
                .unwrap()
        );
        assert!(
            !evaluate_snapshot("user:10", "tenant:1", &roles, &[], "iam:role", "read",)
                .await
                .unwrap()
        );
    }

    #[tokio::test]
    async fn casbin_snapshot_enforces_domain_unassigned_and_exact_matching() {
        let roles = vec![role_id(1)];
        let policies = vec![
            policy(1, "tenant:1", "iam:role", "read"),
            policy(2, "tenant:1", "iam:role", "delete"),
            policy(1, "tenant:1", "iam:*", "*"),
        ];
        assert!(
            evaluate_snapshot("user:10", "tenant:1", &roles, &policies, "iam:role", "read",)
                .await
                .unwrap()
        );
        assert!(
            !evaluate_snapshot("user:10", "tenant:2", &roles, &policies, "iam:role", "read",)
                .await
                .unwrap()
        );
        assert!(
            !evaluate_snapshot(
                "user:10", "tenant:1", &roles, &policies, "iam:role", "delete",
            )
            .await
            .unwrap()
        );
        assert!(
            !evaluate_snapshot(
                "user:10", "tenant:1", &roles, &policies, "iam:role", "update",
            )
            .await
            .unwrap()
        );
    }

    #[tokio::test]
    async fn ownership_rules_never_override_tenant_or_owner_constraints() {
        let pool = PgPoolOptions::new()
            .connect_lazy("postgres://offline@127.0.0.1:1/offline")
            .unwrap();
        let (_catalog, _roles, authorization) = services(pool);
        let tenant_a = role_id(1);
        let tenant_b = role_id(2);
        let owner = role_id(10);
        let stranger = role_id(11);
        let tenant_principal = principal(PrincipalScope::Tenant, Some(1), 10, 100).await;
        assert!(
            authorization
                .ensure_ownership(&tenant_principal, tenant_a, None, OwnershipRule::TenantWide,)
                .is_ok()
        );
        assert!(
            authorization
                .ensure_ownership(
                    &tenant_principal,
                    tenant_b,
                    Some(owner),
                    OwnershipRule::TenantWide,
                )
                .is_err()
        );
        assert!(
            authorization
                .ensure_ownership(&tenant_principal, tenant_a, None, OwnershipRule::OwnerOnly,)
                .is_err()
        );
        assert!(
            authorization
                .ensure_ownership(
                    &tenant_principal,
                    tenant_a,
                    Some(owner),
                    OwnershipRule::OwnerOnly,
                )
                .is_ok()
        );
        assert!(
            authorization
                .ensure_ownership(
                    &tenant_principal,
                    tenant_a,
                    Some(stranger),
                    OwnershipRule::OwnerOnly,
                )
                .is_err()
        );

        let platform_principal = principal(PrincipalScope::Platform, None, 30, 1).await;
        assert!(
            authorization
                .ensure_ownership(
                    &platform_principal,
                    tenant_a,
                    None,
                    OwnershipRule::TenantWide,
                )
                .is_err()
        );
        assert!(
            authorization
                .ensure_ownership(
                    &platform_principal,
                    tenant_a,
                    Some(owner),
                    OwnershipRule::OwnerOnly,
                )
                .is_err()
        );
        assert!(
            authorization
                .ensure_ownership(
                    &platform_principal,
                    tenant_a,
                    Some(role_id(30)),
                    OwnershipRule::OwnerOnly,
                )
                .is_err()
        );

        let authenticated = principal(PrincipalScope::Authenticated, None, 10, 1).await;
        assert!(
            authorization
                .ensure_ownership(
                    &authenticated,
                    tenant_a,
                    Some(owner),
                    OwnershipRule::TenantWide,
                )
                .is_err()
        );
    }

    #[sqlx::test(migrator = "iam_database::MIGRATOR")]
    async fn authorization_uses_live_database_state_and_isolates_domains(pool: PgPool) {
        seed_principals(&pool).await;
        let (catalog, roles, authorization) = services(pool.clone());
        catalog.sync().await.unwrap();
        let tenant_a = iam_http::Security::new(PrincipalBackend {
            user_id: role_id(10),
            tenant_id: Some(role_id(1)),
            member_id: role_id(100),
            platform: false,
        })
        .establish(RoutePolicy::Tenant, Some("verified"))
        .await
        .unwrap()
        .unwrap();
        let tenant_a = tenant_a.tenant().unwrap().clone();
        let tenant_b = iam_http::Security::new(PrincipalBackend {
            user_id: role_id(10),
            tenant_id: Some(role_id(2)),
            member_id: role_id(101),
            platform: false,
        })
        .establish(RoutePolicy::Tenant, Some("verified"))
        .await
        .unwrap()
        .unwrap();
        let tenant_b = tenant_b.tenant().unwrap().clone();

        let read_role = roles
            .create_for_tenant(
                &tenant_a,
                crate::NewRole {
                    code: "authz_reader".into(),
                    name: "Authz Reader".into(),
                    description: None,
                },
                RequestId::now_v7(),
            )
            .await
            .unwrap();
        let create_role = roles
            .create_for_tenant(
                &tenant_a,
                crate::NewRole {
                    code: "authz_creator".into(),
                    name: "Authz Creator".into(),
                    description: None,
                },
                RequestId::now_v7(),
            )
            .await
            .unwrap();
        let tenant_b_role = roles
            .create_for_tenant(
                &tenant_b,
                crate::NewRole {
                    code: "authz_reader".into(),
                    name: "Authz Reader B".into(),
                    description: None,
                },
                RequestId::now_v7(),
            )
            .await
            .unwrap();
        roles
            .grant_permission_for_tenant(
                &tenant_a,
                read_role.id,
                "iam:role:read",
                RequestId::now_v7(),
            )
            .await
            .unwrap();
        roles
            .grant_permission_for_tenant(
                &tenant_a,
                create_role.id,
                "iam:role:create",
                RequestId::now_v7(),
            )
            .await
            .unwrap();
        roles
            .assign_member_role_for_tenant(
                &tenant_a,
                tenant_a.member_id(),
                read_role.id,
                RequestId::now_v7(),
            )
            .await
            .unwrap();
        roles
            .assign_member_role_for_tenant(
                &tenant_a,
                tenant_a.member_id(),
                create_role.id,
                RequestId::now_v7(),
            )
            .await
            .unwrap();
        roles
            .grant_permission_for_tenant(
                &tenant_b,
                tenant_b_role.id,
                "iam:role:read",
                RequestId::now_v7(),
            )
            .await
            .unwrap();
        roles
            .assign_member_role_for_tenant(
                &tenant_b,
                tenant_b.member_id(),
                tenant_b_role.id,
                RequestId::now_v7(),
            )
            .await
            .unwrap();

        let principal_a = principal(PrincipalScope::Tenant, Some(1), 10, 100).await;
        let principal_b = principal(PrincipalScope::Tenant, Some(2), 10, 101).await;
        authorization
            .authorize(&principal_a, "iam:role:read")
            .await
            .unwrap();
        authorization
            .authorize(&principal_a, "iam:role:create")
            .await
            .unwrap();
        assert!(
            authorization
                .authorize(&principal_a, "iam:role:delete")
                .await
                .is_err()
        );
        authorization
            .authorize(&principal_b, "iam:role:read")
            .await
            .unwrap();
        assert!(
            authorization
                .authorize(&principal_b, "iam:role:create")
                .await
                .is_err()
        );

        let read_permission = catalog
            .get_active_permission("iam:role:read")
            .await
            .unwrap();
        roles
            .revoke_permission_for_tenant(
                &tenant_a,
                read_role.id,
                read_permission.id,
                RequestId::now_v7(),
            )
            .await
            .unwrap();
        assert!(
            authorization
                .authorize(&principal_a, "iam:role:read")
                .await
                .is_err()
        );
        authorization
            .authorize(&principal_a, "iam:role:create")
            .await
            .unwrap();

        let create_permission = catalog
            .get_active_permission("iam:role:create")
            .await
            .unwrap();
        sqlx::query("UPDATE permissions SET status = 'disabled' WHERE id = $1")
            .bind(create_permission.id.get())
            .execute(&pool)
            .await
            .unwrap();
        assert!(
            authorization
                .authorize(&principal_a, "iam:role:create")
                .await
                .is_err()
        );
        sqlx::query("UPDATE permissions SET status = 'active' WHERE id = $1")
            .bind(create_permission.id.get())
            .execute(&pool)
            .await
            .unwrap();
        let create_role_loaded = roles
            .get_for_tenant(&tenant_a, create_role.id)
            .await
            .unwrap();
        roles
            .update_for_tenant(
                &tenant_a,
                create_role.id,
                crate::RoleChanges {
                    name: None,
                    description: None,
                    status: Some(crate::RoleStatus::Disabled),
                    version: create_role_loaded.version,
                },
                RequestId::now_v7(),
            )
            .await
            .unwrap();
        assert!(
            authorization
                .authorize(&principal_a, "iam:role:create")
                .await
                .is_err()
        );

        roles
            .grant_permission_for_tenant(
                &tenant_a,
                read_role.id,
                "iam:role:read",
                RequestId::now_v7(),
            )
            .await
            .unwrap();
        authorization
            .authorize(&principal_a, "iam:role:read")
            .await
            .unwrap();
        sqlx::query("UPDATE tenant_members SET status = 'disabled' WHERE id = 100")
            .execute(&pool)
            .await
            .unwrap();
        assert!(
            authorization
                .authorize(&principal_a, "iam:role:read")
                .await
                .is_err()
        );
        sqlx::query("UPDATE tenant_members SET status = 'active' WHERE id = 100")
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("UPDATE users SET status = 'disabled' WHERE id = 10")
            .execute(&pool)
            .await
            .unwrap();
        assert!(
            authorization
                .authorize(&principal_a, "iam:role:read")
                .await
                .is_err()
        );
        assert!(
            authorization
                .authorize(&principal_b, "iam:role:read")
                .await
                .is_err()
        );
    }

    #[sqlx::test(migrator = "iam_database::MIGRATOR")]
    async fn platform_roles_are_separate_and_loading_errors_fail_closed(pool: PgPool) {
        seed_principals(&pool).await;
        let (catalog, roles, authorization) = services(pool.clone());
        catalog.sync().await.unwrap();
        let platform_actor = crate::AuditActor {
            request_id: RequestId::now_v7(),
            actor_id: role_id(30),
        };
        let platform_role = roles
            .create_platform(
                crate::NewRole {
                    code: "platform_authz".into(),
                    name: "Platform Authz".into(),
                    description: None,
                },
                platform_actor,
            )
            .await
            .unwrap();
        roles
            .grant_permission_for_platform(platform_role.id, "platform:role:read", platform_actor)
            .await
            .unwrap();
        roles
            .assign_platform_user_role(role_id(30), platform_role.id, platform_actor)
            .await
            .unwrap();
        let platform_principal = principal(PrincipalScope::Platform, None, 30, 1).await;
        authorization
            .authorize(&platform_principal, "platform:role:read")
            .await
            .unwrap();
        assert!(
            authorization
                .authorize(&platform_principal, "iam:role:read")
                .await
                .is_err()
        );
        assert!(
            authorization
                .authorize(&platform_principal, "platform:role:delete")
                .await
                .is_err()
        );

        let offline_pool = PgPoolOptions::new()
            .acquire_timeout(Duration::from_millis(50))
            .connect_lazy("postgres://offline@127.0.0.1:1/offline")
            .unwrap();
        let (_catalog, _roles, offline_authorization) = services(offline_pool);
        assert!(
            offline_authorization
                .authorize(&platform_principal, "platform:role:read")
                .await
                .is_err()
        );
    }
}
