//! Helpers shared by the integration tests. Tests only ever talk to loopback servers.
#![allow(dead_code)]

use acw::backend::HyperBackend;
use acw::domain::{RequestRun, RequestSpec, ResponseSnapshot, RunOutcome};
use url::Url;

pub fn backend() -> HyperBackend {
    HyperBackend::new(tokio::runtime::Handle::current())
}

pub fn spec(url: &str) -> RequestSpec {
    RequestSpec::get(Url::parse(url).expect("valid URL"))
}

/// A request that skips certificate verification, for the self-signed test server.
pub fn insecure(url: &str) -> RequestSpec {
    let mut spec = spec(url);
    spec.verify_tls = false;
    spec
}

pub fn response(run: &RequestRun) -> &ResponseSnapshot {
    match &run.outcome {
        RunOutcome::Completed(response) => response,
        other => panic!("expected a response, got {other:?}"),
    }
}
