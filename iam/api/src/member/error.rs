use super::domain::ValidationIssue;
use crate::FailureReason;
use axum::{
    Json,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use iam_http::{AppError, FieldError, Problem};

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

    fn status(&self) -> StatusCode {
        match self {
            Self::Unauthenticated => StatusCode::UNAUTHORIZED,
            Self::TenantAccessDenied => StatusCode::FORBIDDEN,
            Self::TenantNotFound | Self::NotFound | Self::UserNotFound => StatusCode::NOT_FOUND,
            Self::AlreadyExists | Self::InvalidTransition => StatusCode::CONFLICT,
            Self::Validation(_) => StatusCode::UNPROCESSABLE_ENTITY,
            Self::Internal => StatusCode::INTERNAL_SERVER_ERROR,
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

impl IntoResponse for MemberError {
    fn into_response(self) -> Response {
        if matches!(self, Self::Unauthenticated) {
            return AppError::Unauthorized.into_response();
        }
        let status = self.status();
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_all_member_error_codes_statuses_and_failure_reasons() {
        let cases = [
            (
                MemberError::Unauthenticated,
                "AUTH.AUTHENTICATION_REQUIRED",
                StatusCode::UNAUTHORIZED,
                "validation",
            ),
            (
                MemberError::TenantAccessDenied,
                "TENANT.ACCESS_DENIED",
                StatusCode::FORBIDDEN,
                "denied",
            ),
            (
                MemberError::TenantNotFound,
                "TENANT.NOT_FOUND",
                StatusCode::NOT_FOUND,
                "validation",
            ),
            (
                MemberError::NotFound,
                "MEMBER.NOT_FOUND",
                StatusCode::NOT_FOUND,
                "validation",
            ),
            (
                MemberError::AlreadyExists,
                "MEMBER.ALREADY_EXISTS",
                StatusCode::CONFLICT,
                "conflict",
            ),
            (
                MemberError::InvalidTransition,
                "MEMBER.INVALID_TRANSITION",
                StatusCode::CONFLICT,
                "conflict",
            ),
            (
                MemberError::UserNotFound,
                "MEMBER.USER_NOT_FOUND",
                StatusCode::NOT_FOUND,
                "validation",
            ),
            (
                MemberError::Validation(vec![ValidationIssue::new(
                    "status",
                    "INVALID_STATUS",
                    "invalid",
                )]),
                "MEMBER.VALIDATION_FAILED",
                StatusCode::UNPROCESSABLE_ENTITY,
                "validation",
            ),
            (
                MemberError::Internal,
                "COMMON.INTERNAL_ERROR",
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal",
            ),
        ];
        for (error, code, status, reason) in cases {
            assert_eq!(error.code(), code);
            assert_eq!(error.status(), status);
            assert_eq!(error.failure_reason().as_str(), reason);
        }
    }
}
