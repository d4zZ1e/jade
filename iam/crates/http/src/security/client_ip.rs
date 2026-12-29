use super::middleware::Protection;
use crate::context::RequestContext;
use axum::{
    extract::{Request, State},
    middleware::Next,
    response::Response,
};
use std::{net::IpAddr, sync::Arc};

pub(super) async fn trusted_proxy(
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

#[cfg(test)]
mod tests {
    use super::*;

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
