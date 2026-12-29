use super::{
    client_ip::trusted_proxy,
    middleware::{Protection, envelope, normalize_errors, panic_response, timeout_and_ip},
    options::HttpOptions,
    rate_limit::SubjectBudget,
};
use crate::context::{RequestContext, RoutePolicy, Security, SecurityBackend};
use crate::id::SnowflakeId;
use crate::{AppError, access_log::middleware as access_log};
use axum::{
    Router,
    extract::{Request, State},
    http::{HeaderValue, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::MethodRouter,
};
use std::sync::Arc;
use tower::ServiceBuilder;
use tower_http::{
    catch_panic::CatchPanicLayer,
    cors::{AllowOrigin, CorsLayer},
    limit::RequestBodyLimitLayer,
};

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
pub fn protect(router: PolicyRouter, options: HttpOptions) -> Result<Router, AppError> {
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
    let state = Arc::new(Protection::new(options));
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
    if let Err(error) = state.security.validate_user(state.policy, &identity).await {
        tracing::warn!(event = "security.denied", "user validation denied");
        return AppError::from(error).into_response();
    }
    let tenant = if state.policy == RoutePolicy::Tenant {
        match request.headers().get("x-tenant-id") {
            None => None,
            Some(v) => match v.to_str().ok().and_then(|s| s.parse::<SnowflakeId>().ok()) {
                Some(id) => Some(id),
                None => return AppError::BadRequest.into_response(),
            },
        }
    } else {
        None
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
        if let Some(tenant) = principal.tenant() {
            request.extensions_mut().insert(tenant.clone());
        }
        let Some(context) = request.extensions_mut().get_mut::<RequestContext>() else {
            return AppError::Internal.into_response();
        };
        context.principal = Some(principal);
    }
    next.run(request).await
}
