use chrono::{DateTime, Utc};
use iam_core::{PrincipalScope, RequestContext, RequestId, SnowflakeId};
use serde::{Deserialize, Serialize};
use serde_json::Value;
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ActorType {
    System,
    Platform,
    Tenant,
}
impl ActorType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Platform => "platform",
            Self::Tenant => "tenant",
        }
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AuditResult {
    Success,
    Failure,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AuditActor {
    pub request_id: RequestId,
    pub actor_id: SnowflakeId,
}

impl AuditActor {
    pub(crate) fn platform_from(context: &RequestContext) -> Option<Self> {
        let principal = context.principal.as_ref()?;
        if principal.scope() != PrincipalScope::Platform {
            return None;
        }
        Some(Self {
            request_id: context.request_id,
            actor_id: principal.identity().user_id(),
        })
    }
}
impl AuditResult {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Success => "success",
            Self::Failure => "failure",
        }
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FailureReason {
    Denied,
    Conflict,
    Validation,
    Internal,
}
impl FailureReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Denied => "denied",
            Self::Conflict => "conflict",
            Self::Validation => "validation",
            Self::Internal => "internal",
        }
    }
}
/// A domain event, never a DTO accepted directly from an external request.
#[derive(Clone, Serialize)]
pub struct AuditEvent {
    pub id: SnowflakeId,
    pub request_id: RequestId,
    pub tenant_id: Option<SnowflakeId>,
    pub actor_type: ActorType,
    pub actor_id: Option<SnowflakeId>,
    pub action: String,
    pub resource_type: String,
    pub resource_id: Option<SnowflakeId>,
    pub before_data: Option<Value>,
    pub after_data: Option<Value>,
    pub result: AuditResult,
    pub failure_reason: Option<FailureReason>,
    pub created_at: DateTime<Utc>,
}
impl AuditEvent {
    pub fn valid(&self) -> bool {
        let token = |s: &str| {
            !s.is_empty()
                && s.len() <= 128
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._:-".contains(&b))
        };
        token(&self.action)
            && token(&self.resource_type)
            && (self.actor_type != ActorType::Tenant || self.tenant_id.is_some())
            && (self.actor_type == ActorType::System || self.actor_id.is_some())
            && (self.result != AuditResult::Success || self.failure_reason.is_none())
    }
}
/// Only approved scalar fields may persist. Nested objects and arrays are not
/// recursively trusted just because their parent field has an approved name.
pub(crate) fn redacted(data: Option<&Value>) -> Option<Value> {
    data.and_then(Value::as_object).map(|object| {
        Value::Object(
            object
                .iter()
                .filter(|(key, value)| {
                    ["code", "name", "status", "version"].contains(&key.as_str())
                        && !value.is_object()
                        && !value.is_array()
                })
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect(),
        )
    })
}

/// Transaction-scoped domain port; no SQLx or HTTP types cross this boundary.
pub(super) trait AuditWriter {
    fn append(
        &mut self,
        event: &AuditEvent,
    ) -> impl std::future::Future<Output = Result<(), AuditWriteError>> + Send;
}
#[derive(Debug, thiserror::Error)]
pub(super) enum AuditWriteError {
    #[error("invalid audit event")]
    Invalid,
    #[error("audit persistence failed")]
    Persistence,
}
