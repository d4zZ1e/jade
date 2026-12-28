use super::domain::ValidationIssue;
use crate::FailureReason;
use axum::{
    Json,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use iam_http::{AppError, FieldError, Problem};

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

impl IntoResponse for UserError {
    fn into_response(self) -> Response {
        if matches!(self, Self::Unauthenticated) {
            return AppError::Unauthorized.into_response();
        }
        let status = match self {
            Self::NotFound => StatusCode::NOT_FOUND,
            Self::UsernameConflict | Self::EmailConflict => StatusCode::CONFLICT,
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
        let problem = Problem {
            problem_type: format!(
                "urn:problem:{}",
                self.code().to_ascii_lowercase().replace(['.', '_'], "-")
            ),
            title: self.to_string(),
            status: status.as_u16(),
            detail: self.to_string(),
            code: self.code().into(),
            request_id: None,
            errors,
        };
        let mut response = (status, Json(problem)).into_response();
        response.headers_mut().insert(
            header::CONTENT_TYPE,
            header::HeaderValue::from_static("application/problem+json"),
        );
        response
    }
}
