//! Connection behavior against a local plain-HTTP server: phase timings,
//! connection reuse, and what a timeout still reports.

mod common;

use std::time::Duration;

use acw::backend::HttpBackend;
use acw::domain::{RunError, RunOutcome};
use common::{backend, response, spec};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

#[tokio::test]
async fn plain_http_has_tcp_time_but_no_dns_or_tls() {
    let addr = acw_test_server::spawn_ephemeral().expect("start test server");

    let run = backend().execute(spec(&format!("http://{addr}/ok"))).await;

    assert_eq!(response(&run).status, 200);
    assert_eq!(response(&run).http_version, "HTTP/1.1");
    assert!(run.timings.tcp.is_some(), "TCP connect is measured");
    assert!(run.timings.dns.is_none(), "an IP address needs no lookup");
    assert!(run.timings.tls.is_none(), "plain HTTP has no handshake");
    assert!(run.connection.tls.is_none());
    assert_eq!(run.connection.remote_addr, Some(addr));
    assert!(!run.connection.reused);
}

#[tokio::test]
async fn a_host_name_is_resolved_and_falls_back_across_addresses() {
    // `localhost` may resolve to ::1 first; the server listens on 127.0.0.1 only.
    let addr = acw_test_server::spawn_ephemeral().expect("start test server");

    let run = backend()
        .execute(spec(&format!("http://localhost:{}/ok", addr.port())))
        .await;

    assert_eq!(response(&run).status, 200);
    assert!(run.timings.dns.is_some(), "the lookup is measured");
}

#[tokio::test]
async fn the_second_request_reuses_the_connection() {
    let addr = acw_test_server::spawn_ephemeral().expect("start test server");
    let backend = backend();
    let url = format!("http://{addr}/ok");

    let first = backend.execute(spec(&url)).await;
    let second = backend.execute(spec(&url)).await;

    assert!(!first.connection.reused);
    assert!(second.connection.reused, "the pooled connection is used");
    assert_eq!(second.connection.remote_addr, first.connection.remote_addr);
    assert!(second.timings.dns.is_none() && second.timings.tcp.is_none());
    assert_eq!(second.timings.setup(), Duration::ZERO);
}

#[tokio::test]
async fn different_servers_never_share_a_connection() {
    let one = acw_test_server::spawn_ephemeral().expect("start test server");
    let two = acw_test_server::spawn_ephemeral().expect("start test server");
    let backend = backend();

    backend.execute(spec(&format!("http://{one}/ok"))).await;
    let other = backend.execute(spec(&format!("http://{two}/ok"))).await;

    assert!(!other.connection.reused);
    assert_eq!(other.connection.remote_addr, Some(two));
}

#[tokio::test]
async fn concurrent_requests_all_complete() {
    let addr = acw_test_server::spawn_ephemeral().expect("start test server");
    let backend = backend();
    let url = format!("http://{addr}/delay/100");

    let (a, b, c) = tokio::join!(
        backend.execute(spec(&url)),
        backend.execute(spec(&url)),
        backend.execute(spec(&url)),
    );

    for run in [&a, &b, &c] {
        assert_eq!(response(run).status, 200);
    }
}

#[tokio::test]
async fn a_slow_body_is_download_time_not_waiting_time() {
    let addr = acw_test_server::spawn_ephemeral().expect("start test server");

    let run = backend()
        .execute(spec(&format!("http://{addr}/slow-body/400")))
        .await;

    assert_eq!(response(&run).body, b"start\nend\n");
    assert!(
        run.timings.download() >= Duration::from_millis(300),
        "{:?}",
        run.timings
    );
    assert!(
        run.timings.waiting() < Duration::from_millis(300),
        "{:?}",
        run.timings
    );
}

#[tokio::test]
async fn a_timeout_still_reports_the_phases_that_finished() {
    let addr = acw_test_server::spawn_ephemeral().expect("start test server");
    let mut request = spec(&format!("http://{addr}/delay/2000"));
    request.timeout = Duration::from_millis(300);

    let run = backend().execute(request).await;

    assert_eq!(run.outcome, RunOutcome::Failed(RunError::Timeout));
    assert!(
        run.timings.tcp.is_some(),
        "connecting finished before the timeout"
    );
    assert_eq!(run.connection.remote_addr, Some(addr));
}

#[tokio::test]
async fn a_connection_the_server_closed_is_not_reused() {
    // A server that answers one request per connection but claims keep-alive.
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("address");
    tokio::spawn(async move {
        loop {
            let Ok((mut stream, _)) = listener.accept().await else {
                return;
            };
            let mut buffer = [0_u8; 2048];
            let _ = stream.read(&mut buffer).await;
            let reply = "HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\nok";
            let _ = stream.write_all(reply.as_bytes()).await;
            // Dropping the stream closes it, despite the implied keep-alive.
        }
    });
    let backend = backend();
    let url = format!("http://{addr}/");

    let first = backend.execute(spec(&url)).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    let second = backend.execute(spec(&url)).await;

    assert_eq!(response(&first).status, 200);
    assert_eq!(
        response(&second).status,
        200,
        "the stale connection is replaced"
    );
    assert!(!second.connection.reused);
}
