//! The capture proxy end to end. A raw TCP client plays the program being
//! captured, and the local test server is the upstream. Only loopback is used.

use std::net::SocketAddr;
use std::time::Duration;

use acw::capture::{CaptureEntry, CaptureServer, CapturedExchange};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

async fn start_capture() -> CaptureServer {
    CaptureServer::start(
        &tokio::runtime::Handle::current(),
        "127.0.0.1:0".parse().expect("address"),
    )
    .await
    .expect("start the capture proxy")
}

/// Sends `request` to `proxy` and reads until the proxy closes the connection.
async fn through_proxy(proxy: SocketAddr, request: &str) -> String {
    let mut stream = TcpStream::connect(proxy)
        .await
        .expect("connect to the proxy");
    stream.write_all(request.as_bytes()).await.expect("send");
    let mut reply = Vec::new();
    tokio::time::timeout(Duration::from_secs(5), stream.read_to_end(&mut reply))
        .await
        .expect("the proxy answers in time")
        .expect("read");
    String::from_utf8_lossy(&reply).into_owned()
}

fn body_of(reply: &str) -> &str {
    reply.split_once("\r\n\r\n").map_or("", |(_, body)| body)
}

async fn next_exchange(server: &mut CaptureServer) -> CapturedExchange {
    match tokio::time::timeout(Duration::from_secs(5), server.entries.recv())
        .await
        .expect("an entry arrives")
        .expect("the channel is open")
    {
        CaptureEntry::Exchange(exchange) => exchange,
        other => panic!("expected an exchange, got {other:?}"),
    }
}

#[tokio::test]
async fn a_plain_http_request_is_forwarded_and_recorded_in_full() {
    let upstream = acw_test_server::spawn_ephemeral().expect("start test server");
    let mut capture = start_capture().await;

    let reply = through_proxy(
        capture.addr,
        &format!(
            "GET http://{upstream}/ok HTTP/1.1\r\nHost: {upstream}\r\nAccept: application/json\r\nConnection: close\r\n\r\n"
        ),
    )
    .await;

    assert!(reply.starts_with("HTTP/1.1 200"), "{reply}");
    assert_eq!(body_of(&reply), r#"{"hello":"world"}"#);

    let exchange = next_exchange(&mut capture).await;
    assert_eq!(exchange.method, "GET");
    assert_eq!(exchange.url, format!("http://{upstream}/ok"));
    assert_eq!(exchange.status, Some(200));
    assert_eq!(exchange.response_body, br#"{"hello":"world"}"#);
    assert!(exchange.request_headers.iter().any(|h| h.name == "accept"));
    assert!(exchange.error.is_none());
}

#[tokio::test]
async fn a_post_body_reaches_the_server_and_is_recorded() {
    let upstream = acw_test_server::spawn_ephemeral().expect("start test server");
    let mut capture = start_capture().await;
    let body = r#"{"n":7}"#;

    let reply = through_proxy(
        capture.addr,
        &format!(
            "POST http://{upstream}/echo?q=1 HTTP/1.1\r\nHost: {upstream}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        ),
    )
    .await;

    let echoed: serde_json::Value = serde_json::from_str(body_of(&reply)).expect("echo JSON");
    assert_eq!(echoed["method"], "POST");
    assert_eq!(echoed["query"], "q=1");
    assert_eq!(echoed["body"], body);

    let exchange = next_exchange(&mut capture).await;
    assert_eq!(exchange.request_body, body.as_bytes());
    assert!(!exchange.request_body_truncated);
}

#[tokio::test]
async fn proxy_credentials_and_connection_headers_are_not_forwarded() {
    let upstream = acw_test_server::spawn_ephemeral().expect("start test server");
    let capture = start_capture().await;

    let reply = through_proxy(
        capture.addr,
        &format!(
            "GET http://{upstream}/echo HTTP/1.1\r\nHost: {upstream}\r\nProxy-Authorization: Basic c2VjcmV0\r\nProxy-Connection: keep-alive\r\nX-Keep: yes\r\nConnection: close\r\n\r\n"
        ),
    )
    .await;

    let echoed: serde_json::Value = serde_json::from_str(body_of(&reply)).expect("echo JSON");
    assert!(echoed["headers"].get("proxy-authorization").is_none());
    assert!(echoed["headers"].get("proxy-connection").is_none());
    assert_eq!(echoed["headers"]["x-keep"], "yes");
}

#[tokio::test]
async fn head_and_options_are_forwarded() {
    let upstream = acw_test_server::spawn_ephemeral().expect("start test server");
    let mut capture = start_capture().await;

    let reply = through_proxy(
        capture.addr,
        &format!("OPTIONS http://{upstream}/echo HTTP/1.1\r\nHost: {upstream}\r\nConnection: close\r\n\r\n"),
    )
    .await;

    let echoed: serde_json::Value = serde_json::from_str(body_of(&reply)).expect("echo JSON");
    assert_eq!(echoed["method"], "OPTIONS");
    assert_eq!(next_exchange(&mut capture).await.method, "OPTIONS");
}

#[tokio::test]
async fn an_unreachable_server_is_a_502_and_is_recorded_with_its_error() {
    let closed = {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind");
        listener.local_addr().expect("address")
    };
    let mut capture = start_capture().await;

    let reply = through_proxy(
        capture.addr,
        &format!("GET http://{closed}/ HTTP/1.1\r\nHost: {closed}\r\nConnection: close\r\n\r\n"),
    )
    .await;

    assert!(reply.starts_with("HTTP/1.1 502"), "{reply}");
    let exchange = next_exchange(&mut capture).await;
    assert_eq!(exchange.status, None);
    assert!(exchange.error.expect("error recorded").contains("refused"));
}

#[tokio::test]
async fn a_request_that_is_not_for_a_proxy_gets_an_explanation() {
    let capture = start_capture().await;

    let reply = through_proxy(
        capture.addr,
        "GET /just-a-path HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n",
    )
    .await;

    assert!(reply.starts_with("HTTP/1.1 400"), "{reply}");
    assert!(body_of(&reply).contains("HTTP proxy"));
}

#[tokio::test]
async fn an_unsupported_method_is_refused_clearly() {
    let upstream = acw_test_server::spawn_ephemeral().expect("start test server");
    let capture = start_capture().await;

    let reply = through_proxy(
        capture.addr,
        &format!(
            "TRACE http://{upstream}/ HTTP/1.1\r\nHost: {upstream}\r\nConnection: close\r\n\r\n"
        ),
    )
    .await;

    assert!(reply.starts_with("HTTP/1.1 501"), "{reply}");
}

#[tokio::test]
async fn connect_tunnels_bytes_and_records_only_metadata() {
    let upstream = acw_test_server::spawn_ephemeral().expect("start test server");
    let mut capture = start_capture().await;

    let mut stream = TcpStream::connect(capture.addr).await.expect("connect");
    stream
        .write_all(format!("CONNECT {upstream} HTTP/1.1\r\nHost: {upstream}\r\n\r\n").as_bytes())
        .await
        .expect("send CONNECT");

    // Read the proxy's answer to CONNECT, then talk to the upstream through the tunnel.
    let mut answer = vec![0_u8; 256];
    let read = stream.read(&mut answer).await.expect("read answer");
    assert!(String::from_utf8_lossy(&answer[..read]).starts_with("HTTP/1.1 200"));

    stream
        .write_all(
            format!("GET /ok HTTP/1.1\r\nHost: {upstream}\r\nConnection: close\r\n\r\n").as_bytes(),
        )
        .await
        .expect("send through the tunnel");
    let mut tunnelled = Vec::new();
    stream
        .read_to_end(&mut tunnelled)
        .await
        .expect("read through the tunnel");
    assert!(String::from_utf8_lossy(&tunnelled).contains(r#"{"hello":"world"}"#));

    // A tunnel is recorded when it ends, which is when the client hangs up.
    drop(stream);

    match tokio::time::timeout(Duration::from_secs(5), capture.entries.recv())
        .await
        .expect("an entry arrives")
        .expect("open")
    {
        CaptureEntry::Tunnel(tunnel) => {
            assert_eq!(tunnel.host, "127.0.0.1");
            assert_eq!(tunnel.port, upstream.port());
            assert!(tunnel.bytes_up > 0 && tunnel.bytes_down > 0, "{tunnel:?}");
            assert!(tunnel.error.is_none());
        }
        other => panic!("expected a tunnel, got {other:?}"),
    }
}

#[tokio::test]
async fn connect_to_a_closed_port_is_a_502_with_a_recorded_error() {
    let closed = {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind");
        listener.local_addr().expect("address")
    };
    let mut capture = start_capture().await;

    let reply = through_proxy(
        capture.addr,
        &format!("CONNECT {closed} HTTP/1.1\r\nHost: {closed}\r\nConnection: close\r\n\r\n"),
    )
    .await;

    assert!(reply.starts_with("HTTP/1.1 502"), "{reply}");
    match capture.entries.recv().await.expect("an entry") {
        CaptureEntry::Tunnel(tunnel) => assert!(tunnel.error.is_some()),
        other => panic!("expected a tunnel, got {other:?}"),
    }
}

#[tokio::test]
async fn the_proxy_refuses_to_listen_beyond_loopback() {
    let error = CaptureServer::start(
        &tokio::runtime::Handle::current(),
        "0.0.0.0:0".parse().expect("address"),
    )
    .await
    .err()
    .expect("a public address is refused");
    assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput);
}

#[tokio::test]
async fn a_captured_exchange_can_be_replayed() {
    let upstream = acw_test_server::spawn_ephemeral().expect("start test server");
    let mut capture = start_capture().await;
    through_proxy(
        capture.addr,
        &format!("GET http://{upstream}/echo?again=1 HTTP/1.1\r\nHost: {upstream}\r\nX-Probe: 1\r\nConnection: close\r\n\r\n"),
    )
    .await;
    let exchange = next_exchange(&mut capture).await;

    let spec = exchange.to_request_spec().expect("replayable");
    let run = acw::backend::HttpBackend::execute(
        &acw::backend::HyperBackend::new(tokio::runtime::Handle::current()),
        spec,
    )
    .await;

    let acw::domain::RunOutcome::Completed(response) = run.outcome else {
        panic!("replay failed");
    };
    let echoed: serde_json::Value = serde_json::from_slice(&response.body).expect("JSON");
    assert_eq!(echoed["query"], "again=1");
    assert_eq!(echoed["headers"]["x-probe"], "1");
}
