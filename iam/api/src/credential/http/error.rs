pub(crate) use crate::credential::domain::error::CredentialError;
use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
};
use iam_http::{AppError, FieldError, error_response};

impl IntoResponse for CredentialError {
    fn into_response(self) -> Response {
        if matches!(self, Self::Unauthenticated) {
            return AppError::Unauthorized.into_response();
        }
        let status = match self {
            Self::NotFound => StatusCode::NOT_FOUND,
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
        error_response(status, self.code(), self.to_string(), errors)
    }
}
