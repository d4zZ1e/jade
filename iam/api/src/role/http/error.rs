pub(crate) use crate::role::domain::error::RoleError;
use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
};
use iam_http::{AppError, FieldError, error_response};

impl RoleError {
    pub fn status(&self) -> StatusCode {
        match self {
            Self::Unauthenticated => StatusCode::UNAUTHORIZED,
            Self::TenantAccessDenied => StatusCode::FORBIDDEN,
            Self::NotFound | Self::PermissionNotFound | Self::TenantNotFound => {
                StatusCode::NOT_FOUND
            }
            Self::CodeConflict | Self::SystemProtected | Self::InUse => StatusCode::CONFLICT,
            Self::VersionConflict => StatusCode::PRECONDITION_FAILED,
            Self::Validation(_) | Self::PermissionNotAssignable | Self::AssignmentTargetInvalid => {
                StatusCode::UNPROCESSABLE_ENTITY
            }
            Self::Internal => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }
}

impl IntoResponse for RoleError {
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
    use crate::role::domain::ValidationIssue;

    #[test]
    fn maps_role_error_codes_and_statuses() {
        for (error, code, status, reason) in [
            (
                RoleError::Unauthenticated,
                "AUTH.AUTHENTICATION_REQUIRED",
                StatusCode::UNAUTHORIZED,
                "validation",
            ),
            (
                RoleError::TenantAccessDenied,
                "TENANT.ACCESS_DENIED",
                StatusCode::FORBIDDEN,
                "denied",
            ),
            (
                RoleError::NotFound,
                "ROLE.NOT_FOUND",
                StatusCode::NOT_FOUND,
                "validation",
            ),
            (
                RoleError::CodeConflict,
                "ROLE.CODE_CONFLICT",
                StatusCode::CONFLICT,
                "conflict",
            ),
            (
                RoleError::SystemProtected,
                "ROLE.SYSTEM_PROTECTED",
                StatusCode::CONFLICT,
                "conflict",
            ),
            (
                RoleError::InUse,
                "ROLE.IN_USE",
                StatusCode::CONFLICT,
                "conflict",
            ),
            (
                RoleError::VersionConflict,
                "ROLE.VERSION_CONFLICT",
                StatusCode::PRECONDITION_FAILED,
                "conflict",
            ),
            (
                RoleError::Validation(vec![ValidationIssue::new("code", "INVALID", "bad")]),
                "ROLE.VALIDATION_FAILED",
                StatusCode::UNPROCESSABLE_ENTITY,
                "validation",
            ),
            (
                RoleError::PermissionNotFound,
                "PERMISSION.NOT_FOUND",
                StatusCode::NOT_FOUND,
                "validation",
            ),
            (
                RoleError::PermissionNotAssignable,
                "PERMISSION.NOT_ASSIGNABLE",
                StatusCode::UNPROCESSABLE_ENTITY,
                "validation",
            ),
            (
                RoleError::AssignmentTargetInvalid,
                "ROLE.ASSIGNMENT_TARGET_INVALID",
                StatusCode::UNPROCESSABLE_ENTITY,
                "validation",
            ),
            (
                RoleError::TenantNotFound,
                "TENANT.NOT_FOUND",
                StatusCode::NOT_FOUND,
                "validation",
            ),
            (
                RoleError::Internal,
                "COMMON.INTERNAL_ERROR",
                StatusCode::INTERNAL_SERVER_ERROR,
                "internal",
            ),
        ] {
            assert_eq!(error.code(), code);
            assert_eq!(error.status(), status);
            assert_eq!(error.failure_reason().as_str(), reason);
        }
    }
}
