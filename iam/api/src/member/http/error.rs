pub(crate) use crate::member::domain::error::MemberError;
use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
};
use iam_http::{AppError, FieldError, error_response};

impl MemberError {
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
        error_response(status, self.code(), self.to_string(), errors)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::member::domain::ValidationIssue;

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
