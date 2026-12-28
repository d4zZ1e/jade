#![cfg(unix)]
use std::{
    io::{BufRead, Read, Write},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};
struct Guard(Child);
impl Drop for Guard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
#[test]
fn fixture_server_child() {
    let Ok(port) = std::env::var("IAM_DRAIN_FIXTURE_PORT") else {
        return;
    };
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    let result = runtime.block_on(async {
        let listener = tokio::net::TcpListener::bind((
            std::net::Ipv4Addr::LOCALHOST,
            port.parse::<u16>().unwrap(),
        ))
        .await
        .unwrap();
        let router = axum::Router::new()
            .route(
                "/short",
                axum::routing::get(|| async {
                    println!("fixture-entered");
                    tokio::time::sleep(Duration::from_millis(50)).await;
                    "ok"
                }),
            )
            .route(
                "/long",
                axum::routing::get(|| async {
                    println!("fixture-entered");
                    tokio::time::sleep(Duration::from_secs(5)).await;
                    "long"
                }),
            );
        println!("fixture-ready");
        iam_cli::drain_http(
            listener,
            router,
            iam_cli::shutdown_signal(),
            Duration::from_millis(200),
            || {},
        )
        .await
        .0
    });
    assert_eq!(result.unwrap_err().kind(), std::io::ErrorKind::TimedOut);
    drop(runtime);
}
#[test]
fn sigterm_drains_short_request_and_bounds_long_request() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    let mut child = Guard(
        Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "fixture_server_child", "--nocapture"])
            .env("IAM_DRAIN_FIXTURE_PORT", port.to_string())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let mut output = std::io::BufReader::new(child.0.stdout.take().unwrap());
    let mut line = String::new();
    loop {
        line.clear();
        assert_ne!(output.read_line(&mut line).unwrap(), 0);
        if line.contains("fixture-ready") {
            break;
        }
    }
    let mut short = std::net::TcpStream::connect((std::net::Ipv4Addr::LOCALHOST, port)).unwrap();
    short
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    short
        .write_all(b"GET /short HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        .unwrap();
    let mut long = std::net::TcpStream::connect((std::net::Ipv4Addr::LOCALHOST, port)).unwrap();
    long.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
    long.write_all(b"GET /long HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        .unwrap();
    let mut entered = 0;
    while entered < 2 {
        line.clear();
        assert_ne!(output.read_line(&mut line).unwrap(), 0);
        if line.contains("fixture-entered") {
            entered += 1
        }
    }
    let start = Instant::now();
    assert!(
        Command::new("kill")
            .args(["-TERM", &child.0.id().to_string()])
            .status()
            .unwrap()
            .success()
    );
    let mut response = String::new();
    short.read_to_string(&mut response).unwrap();
    assert!(response.starts_with("HTTP/1.1 200"));
    let mut long_body = Vec::new();
    let _ = long.read_to_end(&mut long_body);
    assert!(long_body.is_empty());
    loop {
        if let Some(status) = child.0.try_wait().unwrap() {
            assert!(status.success());
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(2));
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(start.elapsed() < Duration::from_secs(2));
}
