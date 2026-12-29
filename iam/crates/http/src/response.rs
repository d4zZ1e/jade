use crate::context::{RequestId, SecurityError};
use axum::{
    Json,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use serde::Serialize;

#[derive(Serialize)]
pub struct Success<T> {
    code: u16,
    message: &'static str,
    pub data: T,
    pub request_id: RequestId,
}
impl<T> Success<T> {
    pub fn new(data: T, request_id: RequestId) -> Self {
        Self {
            code: 200,
            message: "success",
            data,
            request_id,
        }
    }
}
impl Success<()> {
    pub fn empty(request_id: RequestId) -> Self {
        Self::new((), request_id)
    }
}
#[derive(Serialize)]
pub struct PaginatedSuccess<T> {
    code: u16,
    message: &'static str,
    pub data: Vec<T>,
    pub pagination: crate::Pagination,
    pub request_id: RequestId,
}
impl<T> PaginatedSuccess<T> {
    pub fn new(data: Vec<T>, pagination: crate::Pagination, request_id: RequestId) -> Self {
        Self {
            code: 200,
            message: "success",
            data,
            pagination,
            request_id,
        }
    }
}
#[derive(Serialize)]
pub struct ErrorEnvelope {
    pub code: String,
    pub message: String,
    pub data: (),
    pub request_id: RequestId,
}
#[derive(Clone, Debug, Serialize)]
pub struct FieldError {
    pub field: String,
    pub code: String,
    pub message: String,
}
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("invalid request")]
    BadRequest,
    #[error("authentication required")]
    Unauthorized,
    #[error("permission denied")]
    Forbidden,
    #[error("tenant access denied")]
    TenantDenied,
    #[error("resource not found")]
    NotFound,
    #[error("method not allowed")]
    MethodNotAllowed,
    #[error("resource conflict")]
    Conflict,
    #[error("precondition failed")]
    PreconditionFailed,
    #[error("request body too large")]
    BodyTooLarge,
    #[error("unsupported media type")]
    UnsupportedMediaType,
    #[error("validation failed")]
    Validation(Vec<FieldError>),
    #[error("rate limit exceeded")]
    RateLimited,
    #[error("internal error")]
    Internal,
    #[error("service unavailable")]
    Unavailable,
    #[error("request timed out")]
    Timeout,
}
#[derive(Clone)]
struct ErrorResponse {
    code: String,
    message: String,
    validation: Vec<FieldError>,
}

pub fn error_response(
    status: StatusCode,
    code: impl Into<String>,
    message: impl Into<String>,
    validation: Vec<FieldError>,
) -> Response {
    let mut response = status.into_response();
    response.extensions_mut().insert(ErrorResponse {
        code: code.into(),
        message: message.into(),
        validation,
    });
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        header::HeaderValue::from_static("application/json"),
    );
    if status == StatusCode::UNAUTHORIZED {
        response.headers_mut().insert(
            header::WWW_AUTHENTICATE,
            header::HeaderValue::from_static("Bearer"),
        );
    }
    if status == StatusCode::TOO_MANY_REQUESTS {
        response
            .headers_mut()
            .insert(header::RETRY_AFTER, header::HeaderValue::from_static("1"));
    }
    response
}

pub async fn finalize_error_response(response: Response, request_id: RequestId) -> Response {
    if !response.status().is_client_error() && !response.status().is_server_error() {
        return response;
    }
    let (mut parts, _) = response.into_parts();
    let error = parts
        .extensions
        .remove::<ErrorResponse>()
        .unwrap_or_else(|| {
            let error = match parts.status {
                StatusCode::BAD_REQUEST => AppError::BadRequest,
                StatusCode::UNAUTHORIZED => AppError::Unauthorized,
                StatusCode::FORBIDDEN => AppError::Forbidden,
                StatusCode::NOT_FOUND => AppError::NotFound,
                StatusCode::METHOD_NOT_ALLOWED => AppError::MethodNotAllowed,
                StatusCode::CONFLICT => AppError::Conflict,
                StatusCode::PRECONDITION_FAILED => AppError::PreconditionFailed,
                StatusCode::PAYLOAD_TOO_LARGE => AppError::BodyTooLarge,
                StatusCode::UNSUPPORTED_MEDIA_TYPE => AppError::UnsupportedMediaType,
                StatusCode::UNPROCESSABLE_ENTITY => AppError::Validation(vec![]),
                StatusCode::TOO_MANY_REQUESTS => AppError::RateLimited,
                StatusCode::SERVICE_UNAVAILABLE => AppError::Unavailable,
                StatusCode::REQUEST_TIMEOUT | StatusCode::GATEWAY_TIMEOUT => {
                    parts.status = StatusCode::GATEWAY_TIMEOUT;
                    AppError::Timeout
                }
                _ => {
                    crate::ErrorDetail::new("http.normalize", "unmapped_response")
                        .record(tracing::Level::ERROR);
                    AppError::Internal
                }
            };
            ErrorResponse {
                code: error.code().into(),
                message: error.to_string(),
                validation: vec![],
            }
        });
    let validation_errors = serde_json::to_string(&error.validation).unwrap_or_default();
    let status_code = parts.status.as_u16();
    if parts.status.is_server_error() {
        tracing::error!(event="http.error", %request_id, status_code, error_code=%error.code, error_message=%error.message, %validation_errors, "request failed");
    } else {
        tracing::warn!(event="http.error", %request_id, status_code, error_code=%error.code, error_message=%error.message, %validation_errors, "request rejected");
    }
    parts.headers.remove(header::CONTENT_LENGTH);
    parts.headers.insert(
        header::CONTENT_TYPE,
        header::HeaderValue::from_static("application/json"),
    );
    let body = Json(ErrorEnvelope {
        code: error.code,
        message: error.message,
        data: (),
        request_id,
    })
    .into_response()
    .into_body();
    Response::from_parts(parts, body)
}
impl AppError {
    pub fn status(&self) -> StatusCode {
        match self {
            Self::BadRequest => StatusCode::BAD_REQUEST,
            Self::Unauthorized => StatusCode::UNAUTHORIZED,
            Self::Forbidden | Self::TenantDenied => StatusCode::FORBIDDEN,
            Self::NotFound => StatusCode::NOT_FOUND,
            Self::MethodNotAllowed => StatusCode::METHOD_NOT_ALLOWED,
            Self::Conflict => StatusCode::CONFLICT,
            Self::PreconditionFailed => StatusCode::PRECONDITION_FAILED,
            Self::BodyTooLarge => StatusCode::PAYLOAD_TOO_LARGE,
            Self::UnsupportedMediaType => StatusCode::UNSUPPORTED_MEDIA_TYPE,
            Self::Validation(_) => StatusCode::UNPROCESSABLE_ENTITY,
            Self::RateLimited => StatusCode::TOO_MANY_REQUESTS,
            Self::Internal => StatusCode::INTERNAL_SERVER_ERROR,
            Self::Unavailable => StatusCode::SERVICE_UNAVAILABLE,
            Self::Timeout => StatusCode::GATEWAY_TIMEOUT,
        }
    }
    pub fn code(&self) -> &'static str {
        match self {
            Self::BadRequest => "COMMON.BAD_REQUEST",
            Self::Unauthorized => "AUTH.AUTHENTICATION_REQUIRED",
            Self::Forbidden => "AUTH.PERMISSION_DENIED",
            Self::TenantDenied => "TENANT.ACCESS_DENIED",
            Self::NotFound => "COMMON.NOT_FOUND",
            Self::MethodNotAllowed => "COMMON.METHOD_NOT_ALLOWED",
            Self::Conflict => "COMMON.CONFLICT",
            Self::PreconditionFailed => "COMMON.PRECONDITION_FAILED",
            Self::BodyTooLarge => "COMMON.BODY_TOO_LARGE",
            Self::UnsupportedMediaType => "COMMON.UNSUPPORTED_MEDIA_TYPE",
            Self::Validation(_) => "COMMON.VALIDATION_FAILED",
            Self::RateLimited => "COMMON.RATE_LIMITED",
            Self::Internal => "COMMON.INTERNAL_ERROR",
            Self::Unavailable => "COMMON.UNAVAILABLE",
            Self::Timeout => "COMMON.TIMEOUT",
        }
    }
    pub fn with_request_id(self, id: Option<RequestId>) -> Response {
        let validation = match &self {
            Self::Validation(fields) => fields.clone(),
            _ => vec![],
        };
        let mut response = error_response(self.status(), self.code(), self.to_string(), validation);
        if let Some(request_id) = id {
            *response.body_mut() = Json(ErrorEnvelope {
                code: self.code().into(),
                message: self.to_string(),
                data: (),
                request_id,
            })
            .into_response()
            .into_body();
        }
        response
    }
}
impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        self.with_request_id(None)
    }
}
impl From<SecurityError> for AppError {
    fn from(e: SecurityError) -> Self {
        match e {
            SecurityError::Unauthorized => Self::Unauthorized,
            SecurityError::Forbidden => Self::Forbidden,
            SecurityError::TenantDenied => Self::TenantDenied,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn envelopes_have_exact_public_fields() {
        let request_id = RequestId::now_v7();
        assert_eq!(
            serde_json::to_value(Success::new(vec![1], request_id)).unwrap(),
            serde_json::json!({"code":200,"message":"success","data":[1],"request_id":request_id})
        );
        assert_eq!(
            serde_json::to_value(Success::empty(request_id)).unwrap(),
            serde_json::json!({"code":200,"message":"success","data":null,"request_id":request_id})
        );
        let page = crate::PageRequest::default().pagination(0);
        assert_eq!(
            serde_json::to_value(PaginatedSuccess::<u8>::new(vec![], page, request_id)).unwrap(),
            serde_json::json!({"code":200,"message":"success","data":[],"request_id":request_id,
                "pagination":{"page":1,"page_size":20,"total":0,"total_pages":0,"has_next":false}})
        );
        assert_eq!(
            serde_json::to_value(ErrorEnvelope {
                code: "USER.NOT_FOUND".into(),
                message: "user not found".into(),
                data: (),
                request_id
            })
            .unwrap(),
            serde_json::json!({"code":"USER.NOT_FOUND","message":"user not found","data":null,"request_id":request_id})
        );
    }
}
