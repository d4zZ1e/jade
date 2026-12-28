//! IAM application modules and route assembly.

pub mod router;
pub mod state;

mod audit;
mod auth;
mod health;
mod member;
mod permission;
mod resource;
mod role;
mod tenant;
mod user;

pub use router::build_router;
pub use state::{AppState, Services};

pub use audit::{ActorType, AuditEvent, AuditResult, AuditService, FailureReason};
