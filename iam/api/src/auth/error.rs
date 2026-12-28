#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub(crate) enum TokenError {
    #[error("token signing failed")]
    Signing,
    #[error("token is invalid")]
    Invalid,
}

#[derive(Debug, thiserror::Error)]
pub enum AuthError {
    #[error("invalid credentials")]
    InvalidCredentials,
    #[error("invalid refresh token")]
    InvalidRefreshToken,
    #[error("login rate limit exceeded")]
    RateLimited { retry_after_secs: u64 },
    #[error("authentication temporarily unavailable")]
    Unavailable,
    #[error("internal error")]
    Internal,
}

impl AuthError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::InvalidCredentials => "AUTH.INVALID_CREDENTIALS",
            Self::InvalidRefreshToken => "AUTH.INVALID_REFRESH_TOKEN",
            Self::RateLimited { .. } => "COMMON.RATE_LIMITED",
            Self::Unavailable => "COMMON.UNAVAILABLE",
            Self::Internal => "COMMON.INTERNAL_ERROR",
        }
    }

    pub(crate) fn retry_after_secs(&self) -> Option<u64> {
        match self {
            Self::RateLimited { retry_after_secs } => Some(*retry_after_secs),
            _ => None,
        }
    }
}

impl axum::response::IntoResponse for AuthError {
    fn into_response(self) -> axum::response::Response {
        use axum::{
            Json,
            http::{HeaderValue, StatusCode, header},
        };
        use iam_http::Problem;

        let status = match self {
            Self::InvalidCredentials | Self::InvalidRefreshToken => StatusCode::UNAUTHORIZED,
            Self::RateLimited { .. } => StatusCode::TOO_MANY_REQUESTS,
            Self::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
            Self::Internal => StatusCode::INTERNAL_SERVER_ERROR,
        };
        let code = self.code();
        let retry_after = self.retry_after_secs();
        let problem = Problem {
            problem_type: format!(
                "urn:problem:{}",
                code.to_ascii_lowercase().replace(['.', '_'], "-")
            ),
            title: self.to_string(),
            status: status.as_u16(),
            detail: self.to_string(),
            code: code.into(),
            request_id: None,
            errors: vec![],
        };
        let mut response = (status, Json(problem)).into_response();
        response.headers_mut().insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/problem+json"),
        );
        if matches!(status, StatusCode::UNAUTHORIZED) {
            response
                .headers_mut()
                .insert(header::WWW_AUTHENTICATE, HeaderValue::from_static("Bearer"));
        }
        if let Some(seconds) = retry_after
            && let Ok(value) = HeaderValue::from_str(&seconds.to_string())
        {
            response.headers_mut().insert(header::RETRY_AFTER, value);
        }
        response
    }
}
