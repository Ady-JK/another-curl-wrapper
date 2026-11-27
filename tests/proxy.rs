//! Proxy support, against small fake proxies running on loopback. Targets use
//! the reserved `.test` domain, which never resolves, so a passing test proves the
//! request really went through the proxy.

mod common;

use acw::backend::{HttpBackend, HyperBackend, ProxyConfig, ProxyEndpoint};
use acw::domain::{RunError, RunOutcome};
use common::{insecure, response, spec};
use std::net::SocketAddr;
use tokio::io::{AsyncReadExt, AsyncWriteExt, copy_bidirectional};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;

fn backend_via(proxy: SocketAddr) -> HyperBackend {
    let endpoint = ProxyEndpoint::parse(&proxy.to_string()).expect("proxy address");
    HyperBackend::with_proxy(
        tokio::runtime::Handle::current(),
        ProxyConfig::all(endpoint),
    )
}

/// Reads one request head (up to the blank line).
async fn read_head(stream: &mut TcpStream) -> String {
    let mut head = Vec::new();
    let mut chunk = [0_u8; 1024];
    while !head.windows(4).any(|window| window == b"\r\n\r\n") {
        let read = stream.read(&mut chunk).await.expect("read request head");
        assert!(read > 0, "client closed before finishing its request");
        head.extend_from_slice(&chunk[..read]);
    }
    String::from_utf8_lossy(&head).into_owned()
}

/// A proxy for plain HTTP: reports the request head it received and answers itself.
async fn plain_proxy() -> (SocketAddr, oneshot::Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("address");
    let (report, received) = oneshot::channel();
    tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.expect("accept");
        let head = read_head(&mut stream).await;
        let _ = report.send(head);
        let reply = "HTTP/1.1 200 OK\r\ncontent-length: 9\r\nconnection: close\r\n\r\nvia-proxy";
        stream.write_all(reply.as_bytes()).await.expect("reply");
    });
    (addr, received)
}

/// A proxy that tunnels `CONNECT` to `upstream`, or refuses with `refuse` status.
async fn connect_proxy(
    upstream: SocketAddr,
    refuse: Option<u16>,
) -> (SocketAddr, oneshot::Receiver<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("address");
    let (report, received) = oneshot::channel();
    tokio::spawn(async move {
        let (mut client, _) = listener.accept().await.expect("accept");
        let head = read_head(&mut client).await;
        let _ = report.send(head);

        if let Some(status) = refuse {
            let reply = format!("HTTP/1.1 {status} Refused\r\n\r\n");
            client.write_all(reply.as_bytes()).await.expect("refuse");
            return;
        }
        let mut upstream = TcpStream::connect(upstream).await.expect("reach upstream");
        client
            .write_all(b"HTTP/1.1 200 Connection established\r\n\r\n")
            .await
            .expect("accept the tunnel");
        let _ = copy_bidirectional(&mut client, &mut upstream).await;
    });
    (addr, received)
}

#[tokio::test]
async fn plain_http_goes_through_the_proxy_in_absolute_form() {
    let (proxy, received) = plain_proxy().await;

    let run = backend_via(proxy)
        .execute(spec("http://app.test:81/path?x=1"))
        .await;

    assert_eq!(response(&run).body, b"via-proxy");
    assert_eq!(
        run.connection.proxy.as_deref(),
        Some(proxy.to_string().as_str())
    );

    let head = received.await.expect("proxy saw the request");
    assert!(
        head.starts_with("GET http://app.test:81/path?x=1 HTTP/1.1\r\n"),
        "request line was: {}",
        head.lines().next().unwrap_or_default()
    );
    assert!(head.to_lowercase().contains("host: app.test:81"), "{head}");
}

#[tokio::test]
async fn https_is_tunnelled_with_connect_and_still_negotiates_http2() {
    let server = acw_test_server::spawn_tls_ephemeral(true).expect("start TLS server");
    let (proxy, received) = connect_proxy(server.addr, None).await;

    let run = backend_via(proxy)
        .execute(insecure("https://app.test:443/ok"))
        .await;

    assert_eq!(response(&run).status, 200);
    assert_eq!(response(&run).http_version, "HTTP/2");
    assert_eq!(
        run.connection.proxy.as_deref(),
        Some(proxy.to_string().as_str())
    );
    assert!(run.timings.tls.is_some());

    let head = received.await.expect("proxy saw the CONNECT");
    assert!(
        head.starts_with("CONNECT app.test:443 HTTP/1.1\r\n"),
        "request line was: {}",
        head.lines().next().unwrap_or_default()
    );
}

#[tokio::test]
async fn a_refused_tunnel_is_a_proxy_error() {
    let server = acw_test_server::spawn_tls_ephemeral(true).expect("start TLS server");
    let (proxy, _received) = connect_proxy(server.addr, Some(403)).await;

    let run = backend_via(proxy)
        .execute(insecure("https://app.test:443/ok"))
        .await;

    let RunOutcome::Failed(RunError::Proxy(detail)) = &run.outcome else {
        panic!("expected a proxy error, got {:?}", run.outcome);
    };
    assert!(detail.contains("403"), "{detail}");
}

#[tokio::test]
async fn a_proxy_that_is_down_is_a_connect_error() {
    let closed = {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        listener.local_addr().expect("address")
    };

    let run = backend_via(closed).execute(spec("http://app.test/")).await;

    assert!(matches!(
        run.outcome,
        RunOutcome::Failed(RunError::Connect(_))
    ));
}

#[tokio::test]
async fn loopback_targets_skip_the_proxy() {
    let addr = acw_test_server::spawn_ephemeral().expect("start test server");
    // Nothing listens on this proxy address; a request that used it would fail.
    let dead_proxy: SocketAddr = "127.0.0.1:9".parse().expect("address");

    let run = backend_via(dead_proxy)
        .execute(spec(&format!("http://{addr}/ok")))
        .await;

    assert_eq!(response(&run).status, 200);
    assert!(run.connection.proxy.is_none());
}
