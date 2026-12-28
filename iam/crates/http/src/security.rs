use crate::AppError;
use axum::{
    Router,
    body::Body,
    extract::{ConnectInfo, MatchedPath, Request, State},
    http::{HeaderValue, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::MethodRouter,
};
use iam_core::{RequestContext, RoutePolicy, Security, SecurityBackend, SnowflakeGenerator};
use std::{
    collections::HashMap,
    net::{IpAddr, SocketAddr},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tower::ServiceBuilder;
use tower_http::{
    catch_panic::CatchPanicLayer,
    cors::{AllowOrigin, CorsLayer},
    limit::RequestBodyLimitLayer,
};
use tracing::Instrument;

use crate::access_log::middleware as access_log;

#[derive(Clone)]
pub struct HttpOptions {
    pub timeout: Duration,
    pub body_limit: usize,
    pub ip_rate: u32,
    pub subject_rate: u32,
    pub rate_capacity: usize,
    pub cors_origins: Vec<String>,
    pub trusted_proxies: Vec<ipnet::IpNet>,
    pub https: bool,
}
impl Default for HttpOptions {
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(30),
            body_limit: 2 * 1024 * 1024,
            ip_rate: 100,
            subject_rate: 100,
            rate_capacity: 10000,
            cors_origins: vec![],
            trusted_proxies: vec![],
            https: false,
        }
    }
}
struct RateLimiter {
    entries: Mutex<HashMap<String, (Instant, u32)>>,
    limit: u32,
    capacity: usize,
}
impl RateLimiter {
    fn new(limit: u32, capacity: usize) -> Self {
        Self {
            entries: Mutex::new(HashMap::new()),
            limit,
            capacity,
        }
    }
    fn check(&self, key: String) -> bool {
        self.check_at(key, Instant::now())
    }
    fn check_at(&self, key: String, now: Instant) -> bool {
        let Ok(mut entries) = self.entries.lock() else {
            return false;
        };
        if !entries.contains_key(&key) {
            entries.retain(|_, (start, _)| {
                now.saturating_duration_since(*start) < Duration::from_secs(1)
            });
            if entries.len() >= self.capacity {
                return false;
            }
        }
        let (start, count) = entries.entry(key).or_insert((now, 0));
        if now.saturating_duration_since(*start) >= Duration::from_secs(1) {
            *start = now;
            *count = 0;
        }
        if *count >= self.limit {
            return false;
        }
        *count += 1;
        true
    }
}
#[derive(Clone)]
struct SubjectBudget(Arc<RateLimiter>);
struct Protection {
    generator: Arc<SnowflakeGenerator>,
    options: HttpOptions,
    ip_limit: RateLimiter,
    subject_limit: Arc<RateLimiter>,
}
/// Routes cannot enter the protected router without a security declaration.
/// ```compile_fail
/// use iam_http::PolicyRouter;
/// let router = PolicyRouter::new().route("/unclassified", axum::routing::get(|| async { "unsafe" }));
/// ```
pub struct PolicyRouter<S = ()> {
    router: Router<S>,
}
pub struct PolicyMethodRouter<S = ()> {
    router: MethodRouter<S>,
}
impl<S: Clone + Send + Sync + 'static> Default for PolicyRouter<S> {
    fn default() -> Self {
        Self::new()
    }
}
impl<S: Clone + Send + Sync + 'static> PolicyRouter<S> {
    pub fn new() -> Self {
        Self {
            router: Router::new(),
        }
    }
    pub fn route(self, path: &str, method: PolicyMethodRouter<S>) -> Self {
        Self {
            router: self.router.route(path, method.router),
        }
    }
    pub fn with_state<S2: Clone + Send + Sync + 'static>(self, state: S) -> PolicyRouter<S2> {
        PolicyRouter {
            router: self.router.with_state(state),
        }
    }
}
/// Applies the outer common chain. Each concrete route must also declare a policy.
pub fn protect(
    router: PolicyRouter,
    generator: Arc<SnowflakeGenerator>,
    options: HttpOptions,
) -> Result<Router, AppError> {
    let origins: Vec<HeaderValue> = options
        .cors_origins
        .iter()
        .map(|s| s.parse().map_err(|_| AppError::BadRequest))
        .collect::<Result<_, _>>()?;
    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::list(origins))
        .allow_methods([
            axum::http::Method::GET,
            axum::http::Method::POST,
            axum::http::Method::PUT,
            axum::http::Method::PATCH,
            axum::http::Method::DELETE,
        ])
        .allow_headers([
            header::AUTHORIZATION,
            header::CONTENT_TYPE,
            header::ACCEPT,
            header::ACCEPT_LANGUAGE,
            axum::http::HeaderName::from_static("x-tenant-id"),
            axum::http::HeaderName::from_static("x-request-id"),
            axum::http::HeaderName::from_static("traceparent"),
        ]);
    let limit = options.body_limit;
    let state = Arc::new(Protection {
        generator,
        ip_limit: RateLimiter::new(options.ip_rate, options.rate_capacity),
        subject_limit: Arc::new(RateLimiter::new(
            options.subject_rate,
            options.rate_capacity,
        )),
        options,
    });
    let router = router
        .router
        .fallback(|| async { AppError::NotFound })
        .method_not_allowed_fallback(|| async { AppError::MethodNotAllowed });
    // Router boundaries erase the changed body types of body-limit and
    // panic layers before an axum Next consumes them.
    let router = router
        .layer(middleware::from_fn_with_state(
            state.clone(),
            timeout_and_ip,
        ))
        .layer(axum::extract::DefaultBodyLimit::max(limit))
        .layer(RequestBodyLimitLayer::new(limit));
    let router = router.layer(
        ServiceBuilder::new()
            .layer(middleware::from_fn_with_state(state.clone(), trusted_proxy))
            .layer(cors),
    );
    let router = router.layer(CatchPanicLayer::custom(panic_response));
    let router = router.layer(middleware::from_fn(normalize_errors));
    let router = router.layer(middleware::from_fn(access_log));
    Ok(router.layer(middleware::from_fn_with_state(state, envelope)))
}

pub fn panic_response(_: Box<dyn std::any::Any + Send + 'static>) -> Response {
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
async fn envelope(
    State(state): State<Arc<Protection>>,
    mut request: Request,
    next: Next,
) -> Response {
    let id = match state.generator.next_id() {
        Ok(id) => id,
        Err(_) => {
            // No fabricated ID: fail the response body and close the transport.
            return Response::builder()
                .status(StatusCode::SERVICE_UNAVAILABLE)
                .header(header::CONNECTION, "close")
                .body(Body::from_stream(futures_util::stream::once(async {
                    Err::<&'static [u8], _>(std::io::Error::other("request identifier unavailable"))
                })))
                .unwrap();
        }
    };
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
async fn normalize_errors(request: Request, next: Next) -> Response {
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
async fn normalize(response: Response, id: iam_core::SnowflakeId) -> Response {
    if !response.status().is_client_error() && !response.status().is_server_error() {
        return response;
    }
    let (mut parts, body) = response.into_parts();
    let is_problem = parts
        .headers
        .get(header::CONTENT_TYPE)
        .is_some_and(|v| v == "application/problem+json");
    let mut problem = if is_problem {
        match axum::body::to_bytes(body, 65536)
            .await
            .ok()
            .and_then(|b| serde_json::from_slice::<crate::Problem>(&b).ok())
        {
            Some(p) => p,
            None => AppError::Internal.problem(Some(id)),
        }
    } else {
        match parts.status {
            StatusCode::NOT_FOUND => AppError::NotFound,
            StatusCode::METHOD_NOT_ALLOWED => AppError::MethodNotAllowed,
            StatusCode::PAYLOAD_TOO_LARGE => AppError::BodyTooLarge,
            StatusCode::REQUEST_TIMEOUT | StatusCode::GATEWAY_TIMEOUT => AppError::Timeout,
            StatusCode::TOO_MANY_REQUESTS => AppError::RateLimited,
            _ => AppError::Internal,
        }
        .problem(Some(id))
    };
    problem.request_id = Some(id);
    parts.status =
        StatusCode::from_u16(problem.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    parts.headers.remove(header::CONTENT_LENGTH);
    parts.headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/problem+json"),
    );
    Response::from_parts(parts, Body::from(serde_json::to_vec(&problem).unwrap()))
}
async fn trusted_proxy(
    State(state): State<Arc<Protection>>,
    mut request: Request,
    next: Next,
) -> Response {
    if let Some(context) = request.extensions().get::<RequestContext>() {
        let ip = resolve_client_ip(
            context.client_ip,
            request
                .headers()
                .get("x-forwarded-for")
                .and_then(|v| v.to_str().ok()),
            &state.options.trusted_proxies,
        );
        if let Some(context) = request.extensions_mut().get_mut::<RequestContext>() {
            context.client_ip = ip;
        }
    }
    next.run(request).await
}
pub fn resolve_client_ip(
    peer: IpAddr,
    forwarded: Option<&str>,
    trusted: &[ipnet::IpNet],
) -> IpAddr {
    let is_trusted = |ip: &IpAddr| trusted.iter().any(|net| net.contains(ip));
    if !is_trusted(&peer) {
        return peer;
    }
    let Some(value) = forwarded.filter(|s| s.len() <= 2048) else {
        return peer;
    };
    let Ok(chain) = value
        .split(',')
        .map(|s| s.trim().parse::<IpAddr>())
        .collect::<Result<Vec<_>, _>>()
    else {
        return peer;
    };
    let mut current = peer;
    for ip in chain.into_iter().rev() {
        if !is_trusted(&current) {
            break;
        }
        current = ip;
    }
    current
}
async fn timeout_and_ip(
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
    match tokio::time::timeout(state.options.timeout, next.run(request)).await {
        Ok(response) => response,
        Err(_) => AppError::Timeout.into_response(),
    }
}
struct RouteSecurity<B> {
    security: Arc<Security<B>>,
    policy: RoutePolicy,
    permission: &'static str,
}
/// The policy argument is mandatory; there is deliberately no permissive default.
pub fn policy_route<B: SecurityBackend, S: Clone + Send + Sync + 'static>(
    router: MethodRouter<S>,
    security: Arc<Security<B>>,
    policy: RoutePolicy,
    permission: &'static str,
) -> PolicyMethodRouter<S> {
    PolicyMethodRouter {
        router: router.route_layer(middleware::from_fn_with_state(
            Arc::new(RouteSecurity {
                security,
                policy,
                permission,
            }),
            authorize::<B>,
        )),
    }
}
async fn authorize<B: SecurityBackend>(
    State(state): State<Arc<RouteSecurity<B>>>,
    mut request: Request,
    next: Next,
) -> Response {
    if state.policy == RoutePolicy::Public {
        return next.run(request).await;
    }
    let bearer = request
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "))
        .filter(|s| s.len() <= 4096);
    let identity = match state.security.authenticate(bearer).await {
        Ok(identity) => identity,
        Err(error) => {
            tracing::warn!(event = "security.denied", "authentication denied");
            return AppError::from(error).into_response();
        }
    };
    // Parse a tenant selection only AFTER authentication has succeeded.
    let tenant = match request.headers().get("x-tenant-id") {
        None => None,
        Some(v) => match v
            .to_str()
            .ok()
            .and_then(|s| s.parse::<iam_core::SnowflakeId>().ok())
        {
            Some(id) => Some(id),
            None => return AppError::BadRequest.into_response(),
        },
    };
    let principal = match state
        .security
        .establish_verified(state.policy, identity, tenant)
        .await
    {
        Ok(principal) => principal,
        Err(error) => {
            tracing::warn!(event = "security.denied", "tenant or scope denied");
            return AppError::from(error).into_response();
        }
    };
    if let Some(principal) = principal {
        tracing::Span::current().record(
            "user_id",
            tracing::field::display(principal.identity().user_id()),
        );
        if let Some(tenant) = principal.tenant() {
            tracing::Span::current()
                .record("tenant_id", tracing::field::display(tenant.tenant_id()));
            tracing::Span::current()
                .record("member_id", tracing::field::display(tenant.member_id()));
            request.extensions_mut().insert(tenant.clone());
        }
        let Some(budget) = request.extensions().get::<SubjectBudget>() else {
            return AppError::Internal.into_response();
        };
        if !budget.0.check(principal.identity().user_id().to_string()) {
            return AppError::RateLimited.into_response();
        }
        if let Err(error) = state.security.authorize(&principal, state.permission).await {
            tracing::warn!(event = "security.denied", "authorization denied");
            return AppError::from(error).into_response();
        }
        let Some(context) = request.extensions_mut().get_mut::<RequestContext>() else {
            return AppError::Internal.into_response();
        };
        context.principal = Some(principal);
    }
    next.run(request).await
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_limits_and_recovery() {
        let l = RateLimiter::new(2, 2);
        let now = Instant::now();
        assert!(l.check_at("a".into(), now));
        assert!(l.check_at("a".into(), now));
        assert!(!l.check_at("a".into(), now));
        assert!(l.check_at("b".into(), now));
        assert!(!l.check_at("c".into(), now));
        assert!(l.check_at("c".into(), now + Duration::from_secs(1)));
    }
    #[test]
    fn forwarded_chain() {
        let t = vec!["10.0.0.0/8".parse().unwrap()];
        assert_eq!(
            resolve_client_ip("1.1.1.1".parse().unwrap(), Some("2.2.2.2"), &t),
            "1.1.1.1".parse::<IpAddr>().unwrap()
        );
        assert_eq!(
            resolve_client_ip("10.0.0.1".parse().unwrap(), Some("8.8.8.8, 10.0.0.2"), &t),
            "8.8.8.8".parse::<IpAddr>().unwrap()
        );
    }
}
