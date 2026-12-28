//! Generic HTTP contracts and protection. No IAM DTOs or repository access.
mod access_log;
mod contract;
mod extract;
mod pagination;
pub use contract::{AppError, FieldError, PatchField, Problem, Success};
pub use extract::{ApiJson, ApiPath, ApiQuery};
pub use pagination::{PageRequest, Pagination};

mod security;
pub use security::{
    HttpOptions, PolicyMethodRouter, PolicyRouter, panic_response, policy_route, protect,
    resolve_client_ip, security_headers,
};
