pub(crate) use crate::resource::domain::error::ResourceError;
use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
};
use iam_http::{FieldError, error_response};

impl ResourceError {
    fn status(&self) -> StatusCode {
        match self {
            Self::ResourceNotFound | Self::PermissionNotFound => StatusCode::NOT_FOUND,
            Self::Conflict | Self::ScopeConflict => StatusCode::CONFLICT,
            Self::Validation(_) => StatusCode::UNPROCESSABLE_ENTITY,
            Self::Internal => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }
}

impl IntoResponse for ResourceError {
    fn into_response(self) -> Response {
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
    use crate::resource::domain::ValidationIssue;

    #[test]
    fn maps_catalog_error_codes_and_statuses() {
        for (error, code, status) in [
            (
                ResourceError::ResourceNotFound,
                "RESOURCE.NOT_FOUND",
                StatusCode::NOT_FOUND,
            ),
            (
                ResourceError::PermissionNotFound,
                "PERMISSION.NOT_FOUND",
                StatusCode::NOT_FOUND,
            ),
            (
                ResourceError::Conflict,
                "CATALOG.CONFLICT",
                StatusCode::CONFLICT,
            ),
            (
                ResourceError::ScopeConflict,
                "CATALOG.SCOPE_CONFLICT",
                StatusCode::CONFLICT,
            ),
            (
                ResourceError::Validation(vec![ValidationIssue::new("code", "INVALID", "bad")]),
                "CATALOG.VALIDATION_FAILED",
                StatusCode::UNPROCESSABLE_ENTITY,
            ),
            (
                ResourceError::Internal,
                "COMMON.INTERNAL_ERROR",
                StatusCode::INTERNAL_SERVER_ERROR,
            ),
        ] {
            assert_eq!(error.code(), code);
            assert_eq!(error.status(), status);
        }
    }
}
