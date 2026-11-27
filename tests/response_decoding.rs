mod common;
use acw::{
    backend::HttpBackend,
    domain::{Method, RunError, RunOutcome},
};
use common::{backend, response, spec};

#[tokio::test]
async fn gzip_brotli_and_stacked_bodies_keep_original_bytes_and_decode() {
    let addr = acw_test_server::spawn_ephemeral().unwrap();
    for encoding in ["gzip", "br", "stacked"] {
        let run = backend()
            .execute(spec(&format!("http://{addr}/compressed/{encoding}")))
            .await;
        let reply = response(&run);
        assert_eq!(reply.display_body(), br#"{"hello":"world"}"#);
        assert_ne!(reply.body, reply.display_body());
        assert!(reply.decoded.is_some());
        assert!(reply.decoding_error.is_none());
        assert!(run.timings.time_to_headers <= run.timings.total);
    }
}

#[tokio::test]
async fn received_limits_apply_to_known_and_chunked_lengths() {
    let addr = acw_test_server::spawn_ephemeral().unwrap();
    for path in ["/bytes/64", "/chunked-bytes/64"] {
        let mut request = spec(&format!("http://{addr}{path}"));
        request.response_body_limit = 16;
        let run = backend().execute(request).await;
        assert!(matches!(
            run.outcome,
            RunOutcome::Failed(RunError::BodyTooLarge {
                limit: 16,
                decoded: false
            })
        ));
    }
}

#[tokio::test]
async fn decoded_limits_stop_expansion_beyond_the_limit() {
    let addr = acw_test_server::spawn_ephemeral().unwrap();
    for encoding in ["gzip", "br", "stacked"] {
        let mut request = spec(&format!("http://{addr}/compressed/{encoding}/4096"));
        request.response_body_limit = 128;
        let run = backend().execute(request).await;
        assert!(matches!(
            run.outcome,
            RunOutcome::Failed(RunError::BodyTooLarge {
                limit: 128,
                decoded: true
            })
        ));
    }
}

#[tokio::test]
async fn exact_limits_work_and_head_does_not_decode_an_absent_body() {
    let addr = acw_test_server::spawn_ephemeral().unwrap();
    let mut request = spec(&format!("http://{addr}/compressed/gzip/4096"));
    request.response_body_limit = 4096;
    assert_eq!(
        response(&backend().execute(request).await)
            .display_body()
            .len(),
        4096
    );
    let mut request = spec(&format!("http://{addr}/bytes/64"));
    request.response_body_limit = 64;
    assert_eq!(response(&backend().execute(request).await).body.len(), 64);
    let mut request = spec(&format!("http://{addr}/compressed/gzip/4096"));
    request.method = Method::Head;
    request.response_body_limit = 1;
    let run = backend().execute(request).await;
    assert!(response(&run).body.is_empty());
    assert!(response(&run).decoded.is_none() && response(&run).decoding_error.is_none());
}

#[tokio::test]
async fn malformed_and_unsupported_encodings_preserve_original_for_inspection() {
    let addr = acw_test_server::spawn_ephemeral().unwrap();
    for encoding in ["malformed", "unknown"] {
        let run = backend()
            .execute(spec(&format!("http://{addr}/compressed/{encoding}")))
            .await;
        let reply = response(&run);
        assert!(!reply.body.is_empty());
        assert!(reply.decoding_error.is_some());
        assert!(reply.decoded.is_none());
    }
}

#[tokio::test]
async fn compressed_responses_work_over_http2() {
    let server = acw_test_server::spawn_tls_ephemeral(true).unwrap();
    let request = common::insecure(&format!(
        "https://127.0.0.1:{}/compressed/br",
        server.addr.port()
    ));
    let run = backend().execute(request).await;
    assert_eq!(response(&run).http_version, "HTTP/2");
    assert_eq!(response(&run).display_body(), br#"{"hello":"world"}"#);
}

#[tokio::test]
async fn stacked_encoding_limits_also_bound_intermediate_decoded_bytes() {
    let addr = acw_test_server::spawn_ephemeral().unwrap();
    let mut request = spec(&format!("http://{addr}/compressed/intermediate"));
    request.response_body_limit = 128;
    let run = backend().execute(request).await;
    assert!(matches!(
        run.outcome,
        RunOutcome::Failed(RunError::BodyTooLarge {
            limit: 128,
            decoded: true
        })
    ));
}
