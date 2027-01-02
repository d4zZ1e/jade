use super::ValidationIssue;
use crate::FailureReason;
use iam_http::AppError;

#[derive(Debug, thiserror::Error)]
pub enum MemberError {
    #[error("authentication required")]
    Unauthenticated,
    #[error("tenant access denied")]
    TenantAccessDenied,
    #[error("tenant not found")]
    TenantNotFound,
    #[error("member not found")]
    NotFound,
    #[error("member already exists")]
    AlreadyExists,
    #[error("invalid member state transition")]
    InvalidTransition,
    #[error("user not found")]
    UserNotFound,
    #[error("member validation failed")]
    Validation(Vec<ValidationIssue>),
    #[error("internal error")]
    Internal,
}

impl MemberError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Unauthenticated => "AUTH.AUTHENTICATION_REQUIRED",
            Self::TenantAccessDenied => "TENANT.ACCESS_DENIED",
            Self::TenantNotFound => "TENANT.NOT_FOUND",
            Self::NotFound => "MEMBER.NOT_FOUND",
            Self::AlreadyExists => "MEMBER.ALREADY_EXISTS",
            Self::InvalidTransition => "MEMBER.INVALID_TRANSITION",
            Self::UserNotFound => "MEMBER.USER_NOT_FOUND",
            Self::Validation(_) => "MEMBER.VALIDATION_FAILED",
            Self::Internal => "COMMON.INTERNAL_ERROR",
        }
    }

    pub(crate) fn failure_reason(&self) -> FailureReason {
        match self {
            Self::TenantAccessDenied => FailureReason::Denied,
            Self::AlreadyExists | Self::InvalidTransition => FailureReason::Conflict,
            Self::Unauthenticated
            | Self::TenantNotFound
            | Self::NotFound
            | Self::UserNotFound
            | Self::Validation(_) => FailureReason::Validation,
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

impl From<ValidationIssue> for MemberError {
    fn from(issue: ValidationIssue) -> Self {
        Self::Validation(vec![issue])
    }
}
