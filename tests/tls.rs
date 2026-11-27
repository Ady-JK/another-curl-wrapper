//! HTTPS against the local self-signed test server: certificate verification,
//! the TLS session details, and HTTP/2 negotiation.

mod common;

use acw::backend::{HttpBackend, certificate_info};
use acw::domain::{RunError, RunOutcome};
use common::{backend, insecure, response, spec};

#[tokio::test]
async fn verification_rejects_a_self_signed_certificate() {
    let server = acw_test_server::spawn_tls_ephemeral(true).expect("start TLS server");

    let run = backend()
        .execute(spec(&format!(
            "https://localhost:{}/ok",
            server.addr.port()
        )))
        .await;

    let RunOutcome::Failed(RunError::Tls(detail)) = &run.outcome else {
        panic!("expected a TLS failure, got {:?}", run.outcome);
    };
    assert!(!detail.is_empty(), "the failure explains itself");
    assert!(
        run.timings.tls.is_some(),
        "the failed handshake is still timed"
    );
}

#[tokio::test]
async fn skipping_verification_connects_and_reports_it() {
    let server = acw_test_server::spawn_tls_ephemeral(true).expect("start TLS server");

    let run = backend()
        .execute(insecure(&format!(
            "https://localhost:{}/ok",
            server.addr.port()
        )))
        .await;

    assert_eq!(response(&run).status, 200);
    let tls = run.connection.tls.as_ref().expect("TLS details");
    assert!(!tls.verified, "the session says verification was skipped");
    assert!(run.timings.tls.is_some());
}

#[tokio::test]
async fn the_tls_session_is_described() {
    let server = acw_test_server::spawn_tls_ephemeral(true).expect("start TLS server");

    let run = backend()
        .execute(insecure(&format!(
            "https://localhost:{}/ok",
            server.addr.port()
        )))
        .await;

    let tls = run.connection.tls.as_ref().expect("TLS details");
    assert_eq!(tls.version, "TLS 1.3");
    assert!(
        tls.cipher.starts_with("TLS13_"),
        "cipher was {}",
        tls.cipher
    );
    assert_eq!(tls.alpn.as_deref(), Some("h2"));
    assert_eq!(tls.chain.len(), 1);

    // What ACW reports is the certificate the server sent.
    let sent = certificate_info(&server.certificate_der).expect("parse the certificate");
    assert_eq!(tls.chain[0], sent);
    assert!(
        tls.chain[0]
            .dns_names
            .iter()
            .any(|name| name == "localhost")
    );
    assert!(tls.chain[0].is_self_signed());
    assert!(tls.chain[0].not_after > tls.chain[0].not_before);
}

#[tokio::test]
async fn http2_is_negotiated_when_the_server_offers_it() {
    let server = acw_test_server::spawn_tls_ephemeral(true).expect("start TLS server");

    let run = backend()
        .execute(insecure(&format!(
            "https://localhost:{}/echo",
            server.addr.port()
        )))
        .await;

    assert_eq!(response(&run).http_version, "HTTP/2");
    assert_eq!(response(&run).status, 200);
}

#[tokio::test]
async fn http2_carries_method_headers_and_body_unchanged() {
    let server = acw_test_server::spawn_tls_ephemeral(true).expect("start TLS server");
    let mut request = insecure(&format!(
        "https://localhost:{}/echo?a=1",
        server.addr.port()
    ));
    request.method = acw::domain::Method::Post;
    request.headers.push(acw::domain::Header {
        name: "X-Probe".to_owned(),
        value: "yes".to_owned(),
    });
    request.body = Some(b"{\"n\":1}".to_vec());

    let run = backend().execute(request).await;

    let echoed: serde_json::Value =
        serde_json::from_slice(&response(&run).body).expect("echo is JSON");
    assert_eq!(echoed["method"], "POST");
    assert_eq!(echoed["query"], "a=1");
    assert_eq!(echoed["headers"]["x-probe"], "yes");
    assert_eq!(echoed["body"], "{\"n\":1}");
}

#[tokio::test]
async fn an_http1_only_server_gets_http1() {
    let server = acw_test_server::spawn_tls_ephemeral(false).expect("start TLS server");

    let run = backend()
        .execute(insecure(&format!(
            "https://localhost:{}/ok",
            server.addr.port()
        )))
        .await;

    assert_eq!(response(&run).http_version, "HTTP/1.1");
    let tls = run.connection.tls.as_ref().expect("TLS details");
    assert_eq!(tls.alpn.as_deref(), Some("http/1.1"));
}

#[tokio::test]
async fn an_http2_connection_is_reused_and_shared() {
    let server = acw_test_server::spawn_tls_ephemeral(true).expect("start TLS server");
    let backend = backend();
    let url = format!("https://localhost:{}/ok", server.addr.port());

    let first = backend.execute(insecure(&url)).await;
    let (second, third) = tokio::join!(
        backend.execute(insecure(&url)),
        backend.execute(insecure(&url))
    );

    assert!(!first.connection.reused);
    assert!(second.connection.reused && third.connection.reused);
    assert!(
        second.timings.tls.is_none(),
        "no handshake on a reused connection"
    );
    // A reused connection still knows its TLS session.
    assert!(second.connection.tls.is_some());
}

#[tokio::test]
async fn verification_settings_are_not_mixed_on_one_connection() {
    let server = acw_test_server::spawn_tls_ephemeral(true).expect("start TLS server");
    let backend = backend();
    let url = format!("https://localhost:{}/ok", server.addr.port());

    backend.execute(insecure(&url)).await;
    // A verifying request must not ride on the unverified connection.
    let strict = backend.execute(spec(&url)).await;

    assert!(matches!(
        strict.outcome,
        RunOutcome::Failed(RunError::Tls(_))
    ));
}
