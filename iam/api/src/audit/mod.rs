//! Audit semantics and persistence belong to the application, not generic HTTP.
mod domain;
mod infrastructure;
mod service;
pub use domain::{ActorType, AuditActor, AuditEvent, AuditResult, FailureReason};
pub use service::AuditService;
pub(crate) use service::OperationActor;
