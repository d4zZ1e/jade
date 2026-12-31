#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub(crate) enum TokenError {
    #[error("token signing failed")]
    Signing,
    #[error("token is invalid")]
    Invalid,
}

#[derive(Debug, thiserror::Error)]
pub enum AuthError {
    #[error("authentication required")]
    AuthenticationRequired,
    #[error("invalid credentials")]
    InvalidCredentials,
    #[error("invalid refresh token")]
    InvalidRefreshToken,
    #[error("tenant access denied")]
    TenantAccessDenied,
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
            Self::AuthenticationRequired => "AUTH.AUTHENTICATION_REQUIRED",
            Self::InvalidCredentials => "AUTH.INVALID_CREDENTIALS",
            Self::InvalidRefreshToken => "AUTH.INVALID_REFRESH_TOKEN",
            Self::TenantAccessDenied => "TENANT.ACCESS_DENIED",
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
        use axum::http::{HeaderValue, StatusCode, header};

        let status = match self {
            Self::AuthenticationRequired => StatusCode::UNAUTHORIZED,
            Self::InvalidCredentials | Self::InvalidRefreshToken => StatusCode::UNAUTHORIZED,
            Self::TenantAccessDenied => StatusCode::FORBIDDEN,
            Self::RateLimited { .. } => StatusCode::TOO_MANY_REQUESTS,
            Self::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
            Self::Internal => StatusCode::INTERNAL_SERVER_ERROR,
        };
        let code = self.code();
        let retry_after = self.retry_after_secs();
        let mut response = iam_http::error_response(status, code, self.to_string(), vec![]);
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
