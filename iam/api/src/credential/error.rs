use super::domain::CredentialValidationIssue;
use crate::{FailureReason, UserError};
use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
};
use iam_http::{AppError, FieldError, error_response};

#[derive(Debug, thiserror::Error)]
pub enum CredentialError {
    #[error("authentication required")]
    Unauthenticated,
    #[error("credential not found")]
    NotFound,
    #[error("credential validation failed")]
    Validation(Vec<CredentialValidationIssue>),
    #[error("internal error")]
    Internal,
}

impl CredentialError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Unauthenticated => "AUTH.AUTHENTICATION_REQUIRED",
            Self::NotFound => "CREDENTIAL.NOT_FOUND",
            Self::Validation(_) => "CREDENTIAL.VALIDATION_FAILED",
            Self::Internal => "COMMON.INTERNAL_ERROR",
        }
    }

    pub(crate) fn failure_reason(&self) -> FailureReason {
        match self {
            Self::Unauthenticated => FailureReason::Denied,
            Self::NotFound | Self::Validation(_) => FailureReason::Validation,
            Self::Internal => FailureReason::Internal,
        }
    }

    pub(crate) fn from_user_error(error: UserError) -> Self {
        match error {
            UserError::Unauthenticated => Self::Unauthenticated,
            UserError::NotFound => Self::NotFound,
            UserError::UsernameConflict
            | UserError::EmailConflict
            | UserError::Validation(_)
            | UserError::Internal => Self::Internal,
        }
    }
}

impl From<CredentialValidationIssue> for CredentialError {
    fn from(issue: CredentialValidationIssue) -> Self {
        Self::Validation(vec![issue])
    }
}

impl IntoResponse for CredentialError {
    fn into_response(self) -> Response {
        if matches!(self, Self::Unauthenticated) {
            return AppError::Unauthorized.into_response();
        }
        let status = match self {
            Self::NotFound => StatusCode::NOT_FOUND,
            Self::Validation(_) => StatusCode::UNPROCESSABLE_ENTITY,
            Self::Internal => StatusCode::INTERNAL_SERVER_ERROR,
            Self::Unauthenticated => unreachable!(),
        };
        let errors = match &self {
            Self::Validation(issues) => issues
                .iter()
                .map(|issue| FieldError {
                    field: issue.field.clone(),
                    code: issue.code.clone(),
                    message: issue.message.clone(),
                })
                .collect(),
            _ => vec![],
        };
        error_response(status, self.code(), self.to_string(), errors)
    }
}
