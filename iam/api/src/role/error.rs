use super::domain::ValidationIssue;
use crate::FailureReason;
use axum::{
    Json,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use iam_http::{AppError, FieldError, Problem};

#[derive(Debug, thiserror::Error)]
pub enum RoleError {
    #[error("authentication required")]
    Unauthenticated,
    #[error("tenant access denied")]
    TenantAccessDenied,
    #[error("role not found")]
    NotFound,
    #[error("role code already exists")]
    CodeConflict,
    #[error("system role is protected")]
    SystemProtected,
    #[error("role is still assigned")]
    InUse,
    #[error("role version conflict")]
    VersionConflict,
    #[error("role validation failed")]
    Validation(Vec<ValidationIssue>),
    #[error("permission not found")]
    PermissionNotFound,
    #[error("permission is not assignable")]
    PermissionNotAssignable,
    #[error("role assignment target is invalid")]
    AssignmentTargetInvalid,
    #[error("tenant not found")]
    TenantNotFound,
    #[error("internal error")]
    Internal,
}

impl RoleError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Unauthenticated => "AUTH.AUTHENTICATION_REQUIRED",
            Self::TenantAccessDenied => "TENANT.ACCESS_DENIED",
            Self::NotFound => "ROLE.NOT_FOUND",
            Self::CodeConflict => "ROLE.CODE_CONFLICT",
            Self::SystemProtected => "ROLE.SYSTEM_PROTECTED",
            Self::InUse => "ROLE.IN_USE",
            Self::VersionConflict => "ROLE.VERSION_CONFLICT",
            Self::Validation(_) => "ROLE.VALIDATION_FAILED",
            Self::PermissionNotFound => "PERMISSION.NOT_FOUND",
            Self::PermissionNotAssignable => "PERMISSION.NOT_ASSIGNABLE",
            Self::AssignmentTargetInvalid => "ROLE.ASSIGNMENT_TARGET_INVALID",
            Self::TenantNotFound => "TENANT.NOT_FOUND",
            Self::Internal => "COMMON.INTERNAL_ERROR",
        }
    }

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

    pub(crate) fn failure_reason(&self) -> FailureReason {
        match self {
            Self::CodeConflict | Self::SystemProtected | Self::InUse | Self::VersionConflict => {
                FailureReason::Conflict
            }
            Self::TenantAccessDenied => FailureReason::Denied,
            Self::Internal => FailureReason::Internal,
            _ => FailureReason::Validation,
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

impl From<ValidationIssue> for RoleError {
    fn from(issue: ValidationIssue) -> Self {
        Self::Validation(vec![issue])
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
