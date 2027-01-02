#[derive(Debug, thiserror::Error)]
pub enum OverviewError {
    #[error("tenant access denied")]
    TenantAccessDenied,
    #[error("tenant not found")]
    NotFound,
    #[error("internal error")]
    Internal,
}

impl OverviewError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::TenantAccessDenied => "TENANT.ACCESS_DENIED",
            Self::NotFound => "TENANT.NOT_FOUND",
            Self::Internal => "COMMON.INTERNAL_ERROR",
        }
    }
}
