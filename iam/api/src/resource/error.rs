use super::domain::ValidationIssue;
use axum::{
    Json,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use iam_http::{AppError, FieldError, Problem};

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

    fn status(&self) -> StatusCode {
        match self {
            Self::ResourceNotFound | Self::PermissionNotFound => StatusCode::NOT_FOUND,
            Self::Conflict | Self::ScopeConflict => StatusCode::CONFLICT,
            Self::Validation(_) => StatusCode::UNPROCESSABLE_ENTITY,
            Self::Internal => StatusCode::INTERNAL_SERVER_ERROR,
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
