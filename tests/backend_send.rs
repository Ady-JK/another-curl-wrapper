use std::net::SocketAddr;

use acw::backend::{HttpBackend, HyperBackend};
use acw::domain::{Header, Method, RequestSpec, RunOutcome};
use serde_json::Value;
use url::Url;

fn backend() -> HyperBackend {
    HyperBackend::new(tokio::runtime::Handle::current())
}

fn echo_url(addr: SocketAddr, query: &str) -> Url {
    Url::parse(&format!("http://{addr}/echo{query}")).expect("test URL is valid")
}

/// Sends `spec` and returns the JSON the echo endpoint reports back.
async fn send_to_echo(spec: RequestSpec) -> Value {
    let run = backend().execute(spec).await;
    let RunOutcome::Completed(response) = run.outcome else {
        panic!("expected a completed run, got {:?}", run.outcome);
    };
    assert_eq!(response.status, 200);
    serde_json::from_slice(&response.body).expect("echo replies with JSON")
}

#[tokio::test]
async fn post_sends_method_headers_and_body_unchanged() {
    let addr = acw_test_server::spawn_ephemeral().expect("test server starts");

    let mut spec = RequestSpec::get(echo_url(addr, ""));
    spec.method = Method::Post;
    spec.headers = vec![
        Header {
            name: "Content-Type".to_owned(),
            value: "application/json".to_owned(),
        },
        Header {
            name: "X-Test".to_owned(),
            value: "abc".to_owned(),
        },
    ];
    spec.body = Some(br#"{"product":42}"#.to_vec());

    let echoed = send_to_echo(spec).await;

    assert_eq!(echoed["method"], "POST");
    assert_eq!(echoed["headers"]["x-test"], "abc");
    assert_eq!(echoed["headers"]["content-type"], "application/json");
    assert_eq!(echoed["body"], r#"{"product":42}"#);
}

#[tokio::test]
async fn every_method_reaches_the_server_by_name() {
    let addr = acw_test_server::spawn_ephemeral().expect("test server starts");

    for method in Method::ALL {
        let mut spec = RequestSpec::get(echo_url(addr, ""));
        spec.method = method;

        if method == Method::Head {
            // A HEAD response has headers but, by definition, no body to read.
            let run = backend().execute(spec).await;
            let RunOutcome::Completed(response) = run.outcome else {
                panic!("expected a completed run, got {:?}", run.outcome);
            };
            assert_eq!(response.status, 200);
            assert!(response.body.is_empty());
            assert!(
                response
                    .headers
                    .iter()
                    .any(|header| header.name == "content-type")
            );
            continue;
        }

        let echoed = send_to_echo(spec).await;
        assert_eq!(echoed["method"], method.as_str());
    }
}

#[tokio::test]
async fn the_query_string_is_sent_as_typed() {
    let addr = acw_test_server::spawn_ephemeral().expect("test server starts");

    let echoed = send_to_echo(RequestSpec::get(echo_url(addr, "?a=1&b=two"))).await;

    assert_eq!(echoed["query"], "a=1&b=two");
}

#[tokio::test]
async fn a_cancelled_request_stops_instead_of_finishing() {
    let addr = acw_test_server::spawn_ephemeral().expect("test server starts");
    let spec = RequestSpec::get(
        Url::parse(&format!("http://{addr}/delay/5000")).expect("test URL is valid"),
    );

    // Dropping the future is how the UI cancels a request.
    let result = tokio::time::timeout(
        std::time::Duration::from_millis(100),
        backend().execute(spec),
    )
    .await;

    assert!(
        result.is_err(),
        "the request should still have been in flight"
    );
}
