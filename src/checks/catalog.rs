use std::time::Duration;

use url::Url;

use crate::domain::{DEFAULT_TIMEOUT, RequestSpec};

pub const TEST_LAB_BASE_URL: &str = "http://127.0.0.1:8080";

/// Builds a GET request for `path` on the test server at `base_url`.
pub fn test_lab_request(base_url: &str, path: &str, timeout: Duration) -> RequestSpec {
    let url = Url::parse(&format!("{base_url}{path}")).expect("test lab URL is valid");
    let mut spec = RequestSpec::get(url);
    spec.timeout = timeout;
    spec
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Expectation {
    /// Completes with `status`, and headers arrive no sooner than `min_time_to_headers`.
    Status {
        status: u16,
        min_time_to_headers: Duration,
    },
    /// Fails because the request timed out.
    Timeout,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Check {
    pub label: &'static str,
    pub path: &'static str,
    pub timeout: Duration,
    pub expectation: Expectation,
}

impl Check {
    pub fn request(&self, base_url: &str) -> RequestSpec {
        test_lab_request(base_url, self.path, self.timeout)
    }
}

pub const TEST_LAB_CHECKS: [Check; 4] = [
    Check {
        label: "/ok returns 200",
        path: "/ok",
        timeout: DEFAULT_TIMEOUT,
        expectation: Expectation::Status {
            status: 200,
            min_time_to_headers: Duration::ZERO,
        },
    },
    Check {
        label: "/delay/500 waits at least 500 ms",
        path: "/delay/500",
        timeout: DEFAULT_TIMEOUT,
        expectation: Expectation::Status {
            status: 200,
            min_time_to_headers: Duration::from_millis(500),
        },
    },
    Check {
        label: "/nope returns 404",
        path: "/nope",
        timeout: DEFAULT_TIMEOUT,
        expectation: Expectation::Status {
            status: 404,
            min_time_to_headers: Duration::ZERO,
        },
    },
    Check {
        label: "/delay/2000 times out at 100 ms",
        path: "/delay/2000",
        timeout: Duration::from_millis(100),
        expectation: Expectation::Timeout,
    },
];
