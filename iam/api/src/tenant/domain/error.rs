use super::ValidationIssue;
use crate::FailureReason;
use iam_http::AppError;

#[derive(Debug, thiserror::Error)]
pub enum TenantError {
    #[error("authentication required")]
    Unauthenticated,
    #[error("tenant not found")]
    NotFound,
    #[error("tenant code already exists")]
    CodeConflict,
    #[error("tenant validation failed")]
    Validation(Vec<ValidationIssue>),
    #[error("internal error")]
    Internal,
}

impl TenantError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Unauthenticated => "AUTH.AUTHENTICATION_REQUIRED",
            Self::NotFound => "TENANT.NOT_FOUND",
            Self::CodeConflict => "TENANT.CODE_CONFLICT",
            Self::Validation(_) => "TENANT.VALIDATION_FAILED",
            Self::Internal => "COMMON.INTERNAL_ERROR",
        }
    }

    pub(crate) fn failure_reason(&self) -> FailureReason {
        match self {
            Self::CodeConflict => FailureReason::Conflict,
            Self::Validation(_) | Self::NotFound | Self::Unauthenticated => {
                FailureReason::Validation
            }
            Self::Internal => FailureReason::Internal,
        }
    }

    pub(crate) fn from_pagination(error: AppError) -> Self {
        match error {
            AppError::Validation(errors) => Self::Validation(
                errors
                    .into_iter()
                    .map(|error| ValidationIssue {
                        field: error.field,
                        code: error.code,
                        message: error.message,
                    })
                    .collect(),
            ),
            _ => Self::Internal,
        }
    }
}

impl From<ValidationIssue> for TenantError {
    fn from(issue: ValidationIssue) -> Self {
        Self::Validation(vec![issue])
    }
}
