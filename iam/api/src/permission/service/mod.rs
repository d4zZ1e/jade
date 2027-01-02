use crate::permission::domain::OwnershipRule;
use crate::permission::domain::repository::AuthorizationRepository;
use crate::permission::infrastructure::policy::evaluate_snapshot;
use iam_database::PgPool;
use iam_http::{Principal, PrincipalScope, SecurityError, SnowflakeId};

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
        let permission = tx
            .find_active_permission(permission_code)
            .await
            .map_err(|_| ())?
            .ok_or(())?;
        if permission.scope != expected_scope {
            return Ok(false);
        }
        let role_ids = match principal.scope() {
            PrincipalScope::Platform => tx
                .active_role_ids_for_platform_user(principal.identity().user_id())
                .await
                .map_err(|_| ())?,
            PrincipalScope::Tenant => {
                let (tenant_id, member_id) = tenant_scope.ok_or(())?;
                tx.active_role_ids_for_member(tenant_id, member_id)
                    .await
                    .map_err(|_| ())?
            }
            _ => return Ok(false),
        };
        let policies = tx.active_policies(&domain).await.map_err(|_| ())?;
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

fn subject(user_id: SnowflakeId) -> String {
    format!("user:{}", user_id.get())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::permission::domain::repository::SnapshotPolicy;
    use crate::permission::infrastructure::policy::evaluate_snapshot;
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
