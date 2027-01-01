//! IAM application modules and route assembly.

mod application;
pub mod router;
pub mod state;

mod audit;
mod auth;
mod credential;
mod error;
mod health;
mod member;
mod overview;
mod permission;
mod resource;
mod role;
mod tenant;
mod user;

pub use router::{build_router, build_router_with_security};
pub use state::{AppState, Services};

pub use application::credential::CredentialUseCases;
pub use application::membership::MemberUseCases;
pub use application::role::RoleService;
pub use audit::{ActorType, AuditActor, AuditEvent, AuditResult, AuditService, FailureReason};
pub use auth::AuthError;
pub use credential::{
    CredentialError, CredentialMetadata, CredentialService, CredentialType, PASSWORD_MAX_BYTES,
    PASSWORD_MIN_BYTES,
};
pub use member::{
    Member, MemberChanges, MemberError, MemberFilter, MemberService, MemberStatus, NewMember,
};
pub use overview::{OverviewError, OverviewService, TenantOverview};
pub use permission::AuthorizationService;
pub use permission::OwnershipRule;
pub use resource::{
    CatalogService, Permission, PermissionFilter, PermissionStatus, Resource, ResourceError,
    ResourceFilter, ResourceScope, ResourceStatus,
};
pub use role::{NewRole, Role, RoleChanges, RoleError, RoleFilter, RoleStatus};
pub use tenant::{
    NewTenant, Tenant, TenantChanges, TenantError, TenantFilter, TenantService, TenantStatus,
};
pub use user::{NewUser, User, UserChanges, UserError, UserFilter, UserService, UserStatus};

// Low-level catalog/role mutation fixtures intentionally start before production
// data. HTTP and application integration tests always use the full MIGRATOR.
#[cfg(test)]
pub(crate) static HISTORICAL_MIGRATOR: std::sync::LazyLock<sqlx::migrate::Migrator> =
    std::sync::LazyLock::new(|| sqlx::migrate::Migrator {
        migrations: std::borrow::Cow::Owned(
            iam_database::MIGRATOR
                .iter()
                .filter(|migration| migration.version <= 202612290001)
                .cloned()
                .collect(),
        ),
        ..sqlx::migrate::Migrator::DEFAULT
    });
