use super::ValidationIssue;
use crate::FailureReason;
use iam_http::AppError;

#[derive(Debug, thiserror::Error)]
pub enum UserError {
    #[error("authentication required")]
    Unauthenticated,
    #[error("user not found")]
    NotFound,
    #[error("username already exists")]
    UsernameConflict,
    #[error("email already exists")]
    EmailConflict,
    #[error("user validation failed")]
    Validation(Vec<ValidationIssue>),
    #[error("internal error")]
    Internal,
}

impl UserError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Unauthenticated => "AUTH.AUTHENTICATION_REQUIRED",
            Self::NotFound => "USER.NOT_FOUND",
            Self::UsernameConflict => "USER.USERNAME_CONFLICT",
            Self::EmailConflict => "USER.EMAIL_CONFLICT",
            Self::Validation(_) => "USER.VALIDATION_FAILED",
            Self::Internal => "COMMON.INTERNAL_ERROR",
        }
    }

    pub(crate) fn failure_reason(&self) -> FailureReason {
        match self {
            Self::UsernameConflict | Self::EmailConflict => FailureReason::Conflict,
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

impl From<ValidationIssue> for UserError {
    fn from(issue: ValidationIssue) -> Self {
        Self::Validation(vec![issue])
    }
}
