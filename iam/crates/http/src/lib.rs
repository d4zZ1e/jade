//! Generic HTTP contracts, protection, contexts, and identifiers. No IAM DTOs or repository access.
mod access_log;
mod context;
mod error_detail;
mod id;
mod pagination;
mod request;
mod response;
mod security;

pub use context::{
    DenyAll, Identity, IdentityEvidence, Principal, PrincipalScope, RequestContext, RequestId,
    RequestIdError, RoutePolicy, Security, SecurityBackend, SecurityError, TenantContext,
};
pub use error_detail::ErrorDetail;
pub use id::{EPOCH_MS, IdError, SnowflakeGenerator, SnowflakeId};
pub use pagination::{PageRequest, Pagination};
pub use request::{ApiJson, ApiPath, ApiQuery, PatchField};
pub use response::{
    AppError, ErrorEnvelope, FieldError, PaginatedSuccess, Success, error_response,
    finalize_error_response,
};
pub use security::{
    HttpOptions, PolicyMethodRouter, PolicyRouter, panic_response, policy_route, protect,
    resolve_client_ip, security_headers,
};
