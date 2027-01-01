use crate::{auth::JwtSecurityBackend, state::AppState};
use axum::Router;
use iam_http::{AppError, HttpOptions, PolicyRouter};
use iam_http::{Security, SecurityBackend};
use std::sync::Arc;

pub fn build_router(state: AppState, options: HttpOptions) -> Result<Router, AppError> {
    let backend = JwtSecurityBackend::new(
        state.services.auth.clone(),
        state.services.user.clone(),
        state.services.member.clone(),
        state.services.role.clone(),
        state.services.authorization.clone(),
    );
    build_router_with_security(state, options, Arc::new(Security::new(backend)))
}

pub fn build_router_with_security<B: SecurityBackend>(
    state: AppState,
    options: HttpOptions,
    security: Arc<Security<B>>,
) -> Result<Router, AppError> {
    let https = options.https;
    let business = PolicyRouter::new();
    let business = crate::auth::routes(business, state.clone(), security.clone());
    let business = crate::user::routes(business, state.clone(), security.clone());
    let business = crate::tenant::routes(business, state.clone(), security.clone());
    let business = crate::member::routes(business, state.clone(), security.clone());
    let business = crate::overview::routes(business, state.clone(), security.clone());
    let business = crate::resource::routes(business, state.clone(), security.clone());
    let business = crate::role::routes(business, state.clone(), security.clone());
    let business = crate::credential::routes(business, state.clone(), security);
    let business = iam_http::protect(business, options)?;
    Ok(business.merge(crate::health::router(state, https)))
}

#[cfg(test)]
mod tests {
    use crate::resource::{PERMISSION_DEFINITIONS, ResourceScope, validate_permission_code};
    use iam_http::RoutePolicy;
    use std::collections::BTreeMap;

    #[test]
    fn route_permissions_are_registered_with_matching_scope() {
        let catalog: BTreeMap<String, ResourceScope> = PERMISSION_DEFINITIONS
            .iter()
            .map(|definition| (definition.code().expect("catalog code"), definition.scope))
            .collect();
        let manifests = [
            crate::user::ROUTE_PERMISSIONS,
            crate::tenant::ROUTE_PERMISSIONS,
            crate::credential::ROUTE_PERMISSIONS,
            crate::member::ROUTE_PERMISSIONS,
            crate::overview::ROUTE_PERMISSIONS,
            crate::resource::ROUTE_PERMISSIONS,
            crate::role::ROUTE_PERMISSIONS,
        ];

        let mut registered = BTreeMap::new();
        for (code, policy) in manifests.into_iter().flatten().copied() {
            validate_permission_code(code).expect("valid route permission code");
            assert!(
                !code.contains('*'),
                "route permission cannot contain wildcard"
            );
            assert!(
                registered.insert(code, policy).is_none(),
                "duplicate route permission: {code}"
            );
            let scope = catalog
                .get(code)
                .unwrap_or_else(|| panic!("route permission not registered in catalog: {code}"));
            let expected_scope = match policy {
                RoutePolicy::Platform => ResourceScope::Platform,
                RoutePolicy::Tenant => ResourceScope::Tenant,
                other => panic!("named permission route has unexpected policy: {other:?}"),
            };
            assert_eq!(*scope, expected_scope, "scope mismatch for {code}");
        }
        assert_eq!(registered.len(), catalog.len());
        for code in catalog.keys() {
            assert!(
                registered.contains_key(code.as_str()),
                "catalog permission is not declared by any route: {code}"
            );
        }
    }
}
