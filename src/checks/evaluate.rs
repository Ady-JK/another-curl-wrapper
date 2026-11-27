use super::catalog::{Check, Expectation};
use crate::domain::{RequestRun, RunError, RunOutcome};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckResult {
    Pass,
    Fail(String),
}

pub fn evaluate(check: &Check, run: &RequestRun) -> CheckResult {
    match (check.expectation, &run.outcome) {
        (
            Expectation::Status {
                status,
                min_time_to_headers,
            },
            RunOutcome::Completed(response),
        ) => {
            if response.status != status {
                CheckResult::Fail(format!("expected status {status}, got {}", response.status))
            } else if run.timings.time_to_headers < min_time_to_headers {
                CheckResult::Fail(format!(
                    "headers arrived after {} ms, expected at least {} ms",
                    run.timings.time_to_headers.as_millis(),
                    min_time_to_headers.as_millis()
                ))
            } else {
                CheckResult::Pass
            }
        }
        (Expectation::Status { .. }, RunOutcome::Failed(error)) => {
            CheckResult::Fail(describe(error))
        }
        (Expectation::Timeout, RunOutcome::Failed(RunError::Timeout)) => CheckResult::Pass,
        (Expectation::Timeout, RunOutcome::Completed(response)) => CheckResult::Fail(format!(
            "expected a timeout, got status {}",
            response.status
        )),
        (Expectation::Timeout, RunOutcome::Failed(error)) => CheckResult::Fail(describe(error)),
    }
}

/// Plain-language message for a failed run. A refused connection almost always
/// means the test server is not running.
pub fn describe(error: &RunError) -> String {
    match error {
        RunError::Connect(_) => {
            "test server not reachable on 127.0.0.1:8080; start it with make server".to_owned()
        }
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::checks::catalog::{TEST_LAB_BASE_URL, TEST_LAB_CHECKS, test_lab_request};
    use crate::domain::{ConnectionInfo, DEFAULT_TIMEOUT, ResponseSnapshot, Timings};

    fn run_with(outcome: RunOutcome, time_to_headers: Duration) -> RequestRun {
        RequestRun {
            request: test_lab_request(TEST_LAB_BASE_URL, "/ok", DEFAULT_TIMEOUT),
            timings: Timings {
                time_to_headers,
                total: time_to_headers,
                ..Timings::default()
            },
            connection: ConnectionInfo::default(),
            outcome,
        }
    }

    fn completed(status: u16) -> RunOutcome {
        RunOutcome::Completed(ResponseSnapshot {
            decoded: None,
            decoding_error: None,
            status,
            http_version: "HTTP/1.1".to_owned(),
            headers: Vec::new(),
            body: Vec::new(),
        })
    }

    #[test]
    fn ok_check_passes_on_200() {
        let check = &TEST_LAB_CHECKS[0];
        let run = run_with(completed(200), Duration::from_millis(2));
        assert_eq!(evaluate(check, &run), CheckResult::Pass);
    }

    #[test]
    fn wrong_status_names_both_codes() {
        let check = &TEST_LAB_CHECKS[0];
        let run = run_with(completed(500), Duration::from_millis(2));
        assert_eq!(
            evaluate(check, &run),
            CheckResult::Fail("expected status 200, got 500".to_owned())
        );
    }

    #[test]
    fn delay_check_fails_when_headers_arrive_early() {
        let check = &TEST_LAB_CHECKS[1];
        let run = run_with(completed(200), Duration::from_millis(120));
        assert!(matches!(evaluate(check, &run), CheckResult::Fail(_)));
    }

    #[test]
    fn delay_check_passes_when_headers_wait_long_enough() {
        let check = &TEST_LAB_CHECKS[1];
        let run = run_with(completed(200), Duration::from_millis(510));
        assert_eq!(evaluate(check, &run), CheckResult::Pass);
    }

    #[test]
    fn timeout_check_passes_on_timeout() {
        let check = &TEST_LAB_CHECKS[3];
        let run = run_with(RunOutcome::Failed(RunError::Timeout), Duration::ZERO);
        assert_eq!(evaluate(check, &run), CheckResult::Pass);
    }

    #[test]
    fn timeout_check_fails_when_request_completes() {
        let check = &TEST_LAB_CHECKS[3];
        let run = run_with(completed(200), Duration::from_millis(5));
        assert_eq!(
            evaluate(check, &run),
            CheckResult::Fail("expected a timeout, got status 200".to_owned())
        );
    }

    #[test]
    fn refused_connection_says_to_start_the_server() {
        let check = &TEST_LAB_CHECKS[0];
        let run = run_with(
            RunOutcome::Failed(RunError::Connect("refused".to_owned())),
            Duration::ZERO,
        );
        let CheckResult::Fail(reason) = evaluate(check, &run) else {
            panic!("expected a failing check");
        };
        assert!(reason.contains("make server"), "reason was: {reason}");
    }
}
