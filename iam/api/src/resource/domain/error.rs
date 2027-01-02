use super::ValidationIssue;
use iam_http::AppError;

#[derive(Debug, thiserror::Error)]
pub enum ResourceError {
    #[error("resource not found")]
    ResourceNotFound,
    #[error("permission not found")]
    PermissionNotFound,
    #[error("catalog definition conflict")]
    Conflict,
    #[error("catalog scope conflict")]
    ScopeConflict,
    #[error("catalog validation failed")]
    Validation(Vec<ValidationIssue>),
    #[error("internal error")]
    Internal,
}

impl ResourceError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::ResourceNotFound => "RESOURCE.NOT_FOUND",
            Self::PermissionNotFound => "PERMISSION.NOT_FOUND",
            Self::Conflict => "CATALOG.CONFLICT",
            Self::ScopeConflict => "CATALOG.SCOPE_CONFLICT",
            Self::Validation(_) => "CATALOG.VALIDATION_FAILED",
            Self::Internal => "COMMON.INTERNAL_ERROR",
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

impl From<ValidationIssue> for ResourceError {
    fn from(issue: ValidationIssue) -> Self {
        Self::Validation(vec![issue])
    }
}
