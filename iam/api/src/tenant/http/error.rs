pub(crate) use crate::tenant::domain::error::TenantError;
use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
};
use iam_http::{AppError, FieldError, error_response};

impl TenantError {
    fn status(&self) -> StatusCode {
        match self {
            Self::Unauthenticated => StatusCode::UNAUTHORIZED,
            Self::NotFound => StatusCode::NOT_FOUND,
            Self::CodeConflict => StatusCode::CONFLICT,
            Self::Validation(_) => StatusCode::UNPROCESSABLE_ENTITY,
            Self::Internal => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }
}

impl IntoResponse for TenantError {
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
    use crate::tenant::domain::ValidationIssue;

    #[test]
    fn maps_tenant_error_codes_and_statuses() {
        let cases = [
            (
                TenantError::Unauthenticated,
                "AUTH.AUTHENTICATION_REQUIRED",
                StatusCode::UNAUTHORIZED,
                "validation",
            ),
            (
                TenantError::NotFound,
                "TENANT.NOT_FOUND",
                StatusCode::NOT_FOUND,
                "validation",
            ),
            (
                TenantError::CodeConflict,
                "TENANT.CODE_CONFLICT",
                StatusCode::CONFLICT,
                "conflict",
            ),
            (
                TenantError::Validation(vec![ValidationIssue::new(
                    "code",
                    "INVALID_CODE",
                    "invalid",
                )]),
                "TENANT.VALIDATION_FAILED",
                StatusCode::UNPROCESSABLE_ENTITY,
                "validation",
            ),
            (
                TenantError::Internal,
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
