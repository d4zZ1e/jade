pub(crate) mod authentication;
pub(crate) mod credential;
pub(crate) mod membership;
pub(crate) mod role;

use crate::{ActorType, AuditActor};
use iam_http::{RequestId, SnowflakeId, TenantContext};

#[derive(Clone, Copy)]
pub(crate) struct OperationActor {
    pub request_id: RequestId,
    pub actor_type: ActorType,
    pub actor_id: SnowflakeId,
    pub tenant_id: Option<SnowflakeId>,
}

impl OperationActor {
    pub fn platform(actor: AuditActor) -> Self {
        Self {
            request_id: actor.request_id,
            actor_type: ActorType::Platform,
            actor_id: actor.actor_id,
            tenant_id: None,
        }
    }

    pub fn platform_for_tenant(tenant_id: SnowflakeId, actor: AuditActor) -> Self {
        Self {
            request_id: actor.request_id,
            actor_type: ActorType::Platform,
            actor_id: actor.actor_id,
            tenant_id: Some(tenant_id),
        }
    }

    pub fn tenant(context: &TenantContext, request_id: RequestId) -> Self {
        Self {
            request_id,
            actor_type: ActorType::Tenant,
            actor_id: context.identity().user_id(),
            tenant_id: Some(context.tenant_id()),
        }
    }
}
