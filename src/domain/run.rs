use std::time::Duration;

use super::{ConnectionInfo, RequestSpec, ResponseSnapshot, RunError};

/// Where the time of one request went. A phase is `None` when it did not happen
/// (a reused connection has no DNS, TCP, or TLS; an IP address needs no lookup)
/// or when the run failed before reaching it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Timings {
    pub dns: Option<Duration>,
    pub tcp: Option<Duration>,
    pub tls: Option<Duration>,
    /// Elapsed time until the response status and headers arrived.
    pub time_to_headers: Duration,
    /// Elapsed time until the response body was fully read, or the run failed.
    pub total: Duration,
}

impl Timings {
    /// Time spent getting a connection ready: DNS, TCP, and TLS.
    pub fn setup(&self) -> Duration {
        self.dns.unwrap_or_default() + self.tcp.unwrap_or_default() + self.tls.unwrap_or_default()
    }

    /// Time from a ready connection until the response headers arrived: sending the
    /// request and waiting for the server.
    pub fn waiting(&self) -> Duration {
        self.time_to_headers.saturating_sub(self.setup())
    }

    /// Time spent reading the response body.
    pub fn download(&self) -> Duration {
        self.total.saturating_sub(self.time_to_headers)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunOutcome {
    Completed(ResponseSnapshot),
    Failed(RunError),
}

/// One executed request: what was sent, how long it took, and what came back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestRun {
    pub request: RequestSpec,
    pub timings: Timings,
    pub connection: ConnectionInfo,
    pub outcome: RunOutcome,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(value: u64) -> Duration {
        Duration::from_millis(value)
    }

    #[test]
    fn phases_add_up_to_the_total() {
        let timings = Timings {
            dns: Some(ms(5)),
            tcp: Some(ms(20)),
            tls: Some(ms(40)),
            time_to_headers: ms(200),
            total: ms(260),
        };
        assert_eq!(timings.setup(), ms(65));
        assert_eq!(timings.waiting(), ms(135));
        assert_eq!(timings.download(), ms(60));
        assert_eq!(
            timings.setup() + timings.waiting() + timings.download(),
            timings.total
        );
    }

    #[test]
    fn a_reused_connection_has_no_setup() {
        let timings = Timings {
            time_to_headers: ms(80),
            total: ms(90),
            ..Timings::default()
        };
        assert_eq!(timings.setup(), Duration::ZERO);
        assert_eq!(timings.waiting(), ms(80));
    }
}
