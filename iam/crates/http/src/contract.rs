use axum::{
    Json,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use iam_core::RequestId;
use serde::{Deserialize, Deserializer, Serialize};

#[derive(Serialize)]
pub struct Success<T> {
    pub data: T,
    pub request_id: RequestId,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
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
#[derive(Serialize, Deserialize)]
pub struct Problem {
    #[serde(rename = "type")]
    pub problem_type: String,
    pub title: String,
    pub status: u16,
    pub detail: String,
    pub code: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub request_id: Option<RequestId>,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub errors: Vec<FieldError>,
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
    pub fn problem(&self, id: Option<RequestId>) -> Problem {
        Problem {
            problem_type: format!(
                "urn:problem:{}",
                self.code().to_ascii_lowercase().replace(['.', '_'], "-")
            ),
            title: self.to_string(),
            status: self.status().as_u16(),
            detail: self.to_string(),
            code: self.code().into(),
            request_id: id,
            errors: match self {
                Self::Validation(fields) => fields.clone(),
                _ => vec![],
            },
        }
    }
    pub fn with_request_id(self, id: Option<RequestId>) -> Response {
        let mut response = (self.status(), Json(self.problem(id))).into_response();
        response.headers_mut().insert(
            header::CONTENT_TYPE,
            header::HeaderValue::from_static("application/problem+json"),
        );
        if matches!(self, Self::Unauthorized) {
            response.headers_mut().insert(
                header::WWW_AUTHENTICATE,
                header::HeaderValue::from_static("Bearer"),
            );
        }
        if matches!(self, Self::RateLimited) {
            response
                .headers_mut()
                .insert(header::RETRY_AFTER, header::HeaderValue::from_static("1"));
        }
        response
    }
}
impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        self.with_request_id(None)
    }
}
impl From<iam_core::SecurityError> for AppError {
    fn from(e: iam_core::SecurityError) -> Self {
        match e {
            iam_core::SecurityError::Unauthorized => Self::Unauthorized,
            iam_core::SecurityError::Forbidden => Self::Forbidden,
            iam_core::SecurityError::TenantDenied => Self::TenantDenied,
        }
    }
}
#[derive(Default, Debug, PartialEq, Eq)]
pub enum PatchField<T> {
    #[default]
    Missing,
    Null,
    Value(T),
}
impl<'de, T: Deserialize<'de>> Deserialize<'de> for PatchField<T> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(match Option::<T>::deserialize(d)? {
            None => Self::Null,
            Some(value) => Self::Value(value),
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[derive(Deserialize)]
    struct Update {
        #[serde(default)]
        name: PatchField<String>,
    }
    #[test]
    fn patch_preserves_three_states() {
        assert_eq!(
            serde_json::from_str::<Update>("{}").unwrap().name,
            PatchField::Missing
        );
        assert_eq!(
            serde_json::from_str::<Update>("{\"name\":null}")
                .unwrap()
                .name,
            PatchField::Null
        );
        assert_eq!(
            serde_json::from_str::<Update>("{\"name\":\"x\"}")
                .unwrap()
                .name,
            PatchField::Value("x".into())
        );
    }
    #[test]
    fn problem_contract() {
        let fixed = "0190f5b2-3c4d-7e5f-8a6b-7c8d9e0f1a2b";
        let p = AppError::Internal.problem(Some(fixed.parse().unwrap()));
        let json = serde_json::to_value(p).unwrap();
        assert_eq!(json["status"], 500);
        assert_eq!(json["request_id"], fixed);
        assert_eq!(json["code"], "COMMON.INTERNAL_ERROR");
    }
}
