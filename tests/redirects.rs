//! Redirect handling end to end: the pure rules against the real test server.

mod common;

use acw::backend::HttpBackend;
use acw::domain::{Header, MAX_REDIRECTS, Redirect, RequestRun, RequestSpec, classify};
use common::{backend, response, spec};

/// Follows redirects the way the app does: one hop at a time, from `classify`.
async fn walk(first: RequestSpec) -> Vec<RequestRun> {
    let backend = backend();
    let mut runs = vec![backend.execute(first).await];
    while runs.len() <= MAX_REDIRECTS {
        let Redirect::Follow(hop) = classify(runs.last().expect("a run")) else {
            break;
        };
        runs.push(backend.execute(hop.request).await);
    }
    runs
}

#[tokio::test]
async fn the_test_server_redirects_with_a_location() {
    let addr = acw_test_server::spawn_ephemeral().expect("start test server");

    let run = backend()
        .execute(spec(&format!("http://{addr}/redirect/1")))
        .await;

    assert_eq!(response(&run).status, 302);
    assert!(matches!(classify(&run), Redirect::Follow(_)));
}

#[tokio::test]
async fn a_chain_is_followed_hop_by_hop_to_the_end() {
    let addr = acw_test_server::spawn_ephemeral().expect("start test server");

    let runs = walk(spec(&format!("http://{addr}/redirect/3"))).await;

    let statuses: Vec<u16> = runs.iter().map(|run| response(run).status).collect();
    assert_eq!(statuses, vec![302, 302, 302, 200]);
    let paths: Vec<&str> = runs.iter().map(|run| run.request.url.path()).collect();
    assert_eq!(
        paths,
        vec!["/redirect/3", "/redirect/2", "/redirect/1", "/redirect/0"]
    );
}

#[tokio::test]
async fn a_redirect_loop_stops_at_the_hop_limit() {
    let addr = acw_test_server::spawn_ephemeral().expect("start test server");
    // /redirect-loop sends the client straight back to itself.
    let looping = format!("http://{addr}/redirect-loop");

    let runs = walk(spec(&looping)).await;

    assert_eq!(
        runs.len(),
        MAX_REDIRECTS + 1,
        "the first request plus the hop limit"
    );
}

#[tokio::test]
async fn a_post_redirected_with_302_arrives_as_a_get_without_its_body() {
    let addr = acw_test_server::spawn_ephemeral().expect("start test server");
    let mut request = spec(&format!("http://{addr}/redirect-to?to=/echo&code=302"));
    request.method = acw::domain::Method::Post;
    request.body = Some(b"secret-ish".to_vec());
    request.headers.push(Header {
        name: "Content-Type".to_owned(),
        value: "text/plain".to_owned(),
    });

    let runs = walk(request).await;

    let echoed: serde_json::Value =
        serde_json::from_slice(&response(runs.last().expect("final run")).body).expect("JSON");
    assert_eq!(echoed["method"], "GET");
    assert_eq!(echoed["body"], "");
    assert!(echoed["headers"].get("content-type").is_none());
}

#[tokio::test]
async fn a_307_keeps_the_method_and_body() {
    let addr = acw_test_server::spawn_ephemeral().expect("start test server");
    let mut request = spec(&format!("http://{addr}/redirect-to?to=/echo&code=307"));
    request.method = acw::domain::Method::Post;
    request.body = Some(b"keep me".to_vec());

    let runs = walk(request).await;

    let echoed: serde_json::Value =
        serde_json::from_slice(&response(runs.last().expect("final run")).body).expect("JSON");
    assert_eq!(echoed["method"], "POST");
    assert_eq!(echoed["body"], "keep me");
}

#[tokio::test]
async fn authorization_is_sent_on_the_same_origin_but_not_to_another_server() {
    let origin = acw_test_server::spawn_ephemeral().expect("start test server");
    let elsewhere = acw_test_server::spawn_ephemeral().expect("start second server");
    let authorization = Header {
        name: "Authorization".to_owned(),
        value: "Bearer do-not-leak".to_owned(),
    };

    let mut same = spec(&format!("http://{origin}/redirect-to?to=/echo"));
    same.headers.push(authorization.clone());
    let same_runs = walk(same).await;

    let mut cross = spec(&format!(
        "http://{origin}/redirect-to?to=http://{elsewhere}/echo"
    ));
    cross.headers.push(authorization);
    let cross_runs = walk(cross).await;

    let echoed = |runs: &[RequestRun]| -> serde_json::Value {
        serde_json::from_slice(&response(runs.last().expect("a run")).body).expect("JSON")
    };
    assert_eq!(
        echoed(&same_runs)["headers"]["authorization"],
        "Bearer do-not-leak"
    );
    assert!(
        echoed(&cross_runs)["headers"]
            .get("authorization")
            .is_none(),
        "the credential must not reach a different origin"
    );
}
