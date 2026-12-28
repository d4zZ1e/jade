//! Shared process lifecycle, independently exercised with test-only routes.
use std::{
    future::{Future, IntoFuture},
    time::Duration,
};
use tokio::{net::TcpListener, time::Instant};
pub async fn shutdown_signal() {
    #[cfg(unix)]
    {
        if let Ok(mut term) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            tokio::select! {_=tokio::signal::ctrl_c()=>{},_=term.recv()=>{}}
        } else {
            let _ = tokio::signal::ctrl_c().await;
        }
    }
    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
    }
}
/// Returns the SAME deadline to the caller for worker and pool cleanup.
pub async fn drain_http<F: Future<Output = ()> + Send, C: FnOnce()>(
    listener: TcpListener,
    router: axum::Router,
    signal: F,
    timeout: Duration,
    on_shutdown: C,
) -> (std::io::Result<()>, Instant) {
    let (tx, mut rx) = tokio::sync::watch::channel(false);
    let server = axum::serve(
        listener,
        router.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .with_graceful_shutdown(async move {
        let _ = rx.changed().await;
    })
    .into_future();
    tokio::pin!(server);
    tokio::select! {
        result=&mut server=>(result,Instant::now()+timeout),
        _=signal=>{
            on_shutdown();let deadline=Instant::now()+timeout;let _=tx.send(true);
            let result=match tokio::time::timeout_at(deadline,&mut server).await{Ok(result)=>result,Err(_)=>Err(std::io::Error::new(std::io::ErrorKind::TimedOut,"shutdown deadline exceeded"))};
            (result,deadline)
        }
    }
}
