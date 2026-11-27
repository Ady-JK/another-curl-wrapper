use std::net::SocketAddr;
use std::time::Duration;

use acw::backend::{HttpBackend, HyperBackend};
use acw::domain::{RequestSpec, RunError, RunOutcome};
use url::Url;

fn backend() -> HyperBackend {
    HyperBackend::new(tokio::runtime::Handle::current())
}

fn url(addr: SocketAddr, path: &str) -> Url {
    Url::parse(&format!("http://{addr}{path}")).expect("test URL is valid")
}

#[tokio::test]
async fn get_ok_returns_status_headers_and_body() {
    let addr = acw_test_server::spawn_ephemeral().expect("test server starts");

    let run = backend().execute(RequestSpec::get(url(addr, "/ok"))).await;

    let RunOutcome::Completed(response) = &run.outcome else {
        panic!("expected a completed run, got {:?}", run.outcome);
    };
    assert_eq!(response.status, 200);
    assert_eq!(response.body, b"{\"hello\":\"world\"}");
    assert!(
        response
            .headers
            .iter()
            .any(|header| header.name == "content-type" && header.value == "application/json")
    );
    assert!(run.timings.time_to_headers <= run.timings.total);
}

#[tokio::test]
async fn unknown_path_completes_with_its_status_not_a_failure() {
    let addr = acw_test_server::spawn_ephemeral().expect("test server starts");

    let run = backend()
        .execute(RequestSpec::get(url(addr, "/nope")))
        .await;

    let RunOutcome::Completed(response) = &run.outcome else {
        panic!("expected a completed run, got {:?}", run.outcome);
    };
    assert_eq!(response.status, 404);
}

#[tokio::test]
async fn server_delay_is_reflected_in_time_to_headers() {
    let addr = acw_test_server::spawn_ephemeral().expect("test server starts");

    let run = backend()
        .execute(RequestSpec::get(url(addr, "/delay/300")))
        .await;

    assert!(matches!(run.outcome, RunOutcome::Completed(_)));
    // The server sleeps before it writes headers, so they cannot arrive sooner.
    assert!(run.timings.time_to_headers >= Duration::from_millis(300));
    assert!(run.timings.total >= run.timings.time_to_headers);
}

#[tokio::test]
async fn response_slower_than_timeout_fails_with_timeout() {
    let addr = acw_test_server::spawn_ephemeral().expect("test server starts");

    let mut spec = RequestSpec::get(url(addr, "/delay/2000"));
    spec.timeout = Duration::from_millis(100);

    let run = backend().execute(spec).await;

    assert_eq!(run.outcome, RunOutcome::Failed(RunError::Timeout));
}

#[tokio::test]
async fn closed_port_fails_with_connect_error() {
    // Bind to get a free port, then release it so nothing is listening there.
    let addr = {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind ephemeral port");
        listener.local_addr().expect("local address")
    };

    let run = backend().execute(RequestSpec::get(url(addr, "/ok"))).await;

    let RunOutcome::Failed(RunError::Connect(detail)) = &run.outcome else {
        panic!("expected a connect failure, got {:?}", run.outcome);
    };
    // The message names the cause, not only "client error (Connect)".
    assert!(
        detail.to_lowercase().contains("refused"),
        "connect error should say why, got: {detail}"
    );
}
