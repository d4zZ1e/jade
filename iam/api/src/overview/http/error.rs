pub(crate) use crate::overview::domain::error::OverviewError;
use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
};
use iam_http::error_response;

impl OverviewError {
    fn status(&self) -> StatusCode {
        match self {
            Self::TenantAccessDenied => StatusCode::FORBIDDEN,
            Self::NotFound => StatusCode::NOT_FOUND,
            Self::Internal => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }
}

impl IntoResponse for OverviewError {
    fn into_response(self) -> Response {
        error_response(self.status(), self.code(), self.to_string(), vec![])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_overview_error_codes_and_statuses() {
        for (error, code, status) in [
            (
                OverviewError::TenantAccessDenied,
                "TENANT.ACCESS_DENIED",
                StatusCode::FORBIDDEN,
            ),
            (
                OverviewError::NotFound,
                "TENANT.NOT_FOUND",
                StatusCode::NOT_FOUND,
            ),
            (
                OverviewError::Internal,
                "COMMON.INTERNAL_ERROR",
                StatusCode::INTERNAL_SERVER_ERROR,
            ),
        ] {
            assert_eq!(error.code(), code);
            assert_eq!(error.status(), status);
        }
    }
}
