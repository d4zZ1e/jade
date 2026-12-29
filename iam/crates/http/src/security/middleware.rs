use super::{
    options::HttpOptions,
    rate_limit::{RateLimiter, SubjectBudget},
};
use crate::AppError;
use crate::context::{RequestContext, RequestId};
use axum::{
    extract::{ConnectInfo, MatchedPath, Request, State},
    http::{HeaderValue, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use std::{
    net::{IpAddr, SocketAddr},
    sync::Arc,
    time::Instant,
};
use tracing::Instrument;

pub(super) struct Protection {
    pub(super) options: HttpOptions,
    ip_limit: RateLimiter,
    pub(super) subject_limit: Arc<RateLimiter>,
}
impl Protection {
    pub(super) fn new(options: HttpOptions) -> Self {
        let ip_limit = RateLimiter::new(options.ip_rate, options.rate_capacity);
        let subject_limit = Arc::new(RateLimiter::new(
            options.subject_rate,
            options.rate_capacity,
        ));
        Self {
            options,
            ip_limit,
            subject_limit,
        }
    }
}
pub fn panic_response(_: Box<dyn std::any::Any + Send + 'static>) -> Response {
    crate::ErrorDetail::new("panic.recovery", "panic").record(tracing::Level::ERROR);
    AppError::Internal.into_response()
}
pub fn security_headers(response: &mut Response, https: bool) {
    for (name, value) in [
        ("x-content-type-options", "nosniff"),
        ("x-frame-options", "DENY"),
        ("referrer-policy", "no-referrer"),
        ("cache-control", "no-store"),
        (
            "content-security-policy",
            "default-src 'none'; frame-ancestors 'none'",
        ),
    ] {
        response.headers_mut().insert(
            axum::http::HeaderName::from_static(name),
            HeaderValue::from_static(value),
        );
    }
    if https {
        response.headers_mut().insert(
            header::STRICT_TRANSPORT_SECURITY,
            HeaderValue::from_static("max-age=31536000"),
        );
    }
}
pub(super) async fn envelope(
    State(state): State<Arc<Protection>>,
    mut request: Request,
    next: Next,
) -> Response {
    let id = RequestId::now_v7();
    let started = Instant::now();
    let method = request.method().clone();
    let route = request
        .extensions()
        .get::<MatchedPath>()
        .map_or("<unmatched>".to_owned(), |p| p.as_str().to_owned());
    let origin = request
        .headers()
        .get(header::ORIGIN)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let peer = request
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map_or(IpAddr::from([127, 0, 0, 1]), |p| p.0.ip());
    let trace_id = request
        .headers()
        .get("traceparent")
        .and_then(|v| v.to_str().ok())
        .and_then(trace_id);
    request
        .extensions_mut()
        .insert(SubjectBudget(state.subject_limit.clone()));
    request.extensions_mut().insert(RequestContext {
        request_id: id,
        trace_id,
        principal: None,
        client_ip: peer,
        started_at: started,
    });
    let span = tracing::info_span!("request",request_id=%id,method=%method,route=%route,user_id=tracing::field::Empty,tenant_id=tracing::field::Empty,member_id=tracing::field::Empty);
    if let Some(trace_id) = request
        .extensions()
        .get::<RequestContext>()
        .and_then(|context| context.trace_id.as_deref())
    {
        span.record("trace_id", trace_id);
    }
    let mut response = next.run(request).instrument(span).await;
    response.headers_mut().insert(
        "x-request-id",
        HeaderValue::from_str(&id.to_string()).unwrap(),
    );
    security_headers(&mut response, state.options.https);
    if let Some(origin) = origin.filter(|o| state.options.cors_origins.contains(o))
        && let Ok(value) = HeaderValue::from_str(&origin)
    {
        response
            .headers_mut()
            .insert(header::ACCESS_CONTROL_ALLOW_ORIGIN, value);
        response
            .headers_mut()
            .append(header::VARY, HeaderValue::from_static("origin"));
    }
    response
}
pub(super) async fn normalize_errors(request: Request, next: Next) -> Response {
    let Some(id) = request
        .extensions()
        .get::<RequestContext>()
        .map(|context| context.request_id)
    else {
        return AppError::Internal.into_response();
    };
    normalize(next.run(request).await, id).await
}
fn trace_id(value: &str) -> Option<String> {
    let bytes = value.as_bytes();
    if bytes.len() != 55 || bytes[2] != b'-' || bytes[35] != b'-' || bytes[52] != b'-' {
        return None;
    }
    if !bytes
        .iter()
        .enumerate()
        .all(|(i, b)| [2, 35, 52].contains(&i) || b.is_ascii_hexdigit())
    {
        return None;
    }
    let id = &value[3..35];
    let span = &value[36..52];
    if id.bytes().all(|b| b == b'0') || span.bytes().all(|b| b == b'0') {
        return None;
    }
    Some(id.to_ascii_lowercase())
}
async fn normalize(response: Response, id: RequestId) -> Response {
    crate::finalize_error_response(response, id).await
}
pub(super) async fn timeout_and_ip(
    State(state): State<Arc<Protection>>,
    request: Request,
    next: Next,
) -> Response {
    let Some(context) = request.extensions().get::<RequestContext>() else {
        return AppError::Internal.into_response();
    };
    if !state.ip_limit.check(context.client_ip.to_string()) {
        return AppError::RateLimited.into_response();
    }
    tokio::time::timeout(state.options.timeout, next.run(request))
        .await
        .unwrap_or_else(|_| {
            crate::ErrorDetail::new("http.timeout", "timeout").record(tracing::Level::ERROR);
            AppError::Timeout.into_response()
        })
}
