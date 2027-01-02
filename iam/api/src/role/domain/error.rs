use super::ValidationIssue;
use crate::FailureReason;
use iam_http::AppError;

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
