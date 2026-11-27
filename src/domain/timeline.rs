use std::time::Duration;

use ::url::Host;

use super::{RequestRun, RunOutcome};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhaseKind {
    Dns,
    Tcp,
    Tls,
    /// Sending the request and waiting for the response headers.
    Waiting,
    Download,
}

impl PhaseKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Dns => "DNS",
            Self::Tcp => "TCP",
            Self::Tls => "TLS",
            Self::Waiting => "Waiting",
            Self::Download => "Download",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhaseState {
    /// The phase ran: it started `start` into the request and lasted `length`.
    Measured { start: Duration, length: Duration },
    /// The phase did not run, or was not reached, and why.
    Skipped(&'static str),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Phase {
    pub kind: PhaseKind,
    pub state: PhaseState,
}

/// The phases of one run in order, ready to draw as a waterfall.
pub fn phases(run: &RequestRun) -> Vec<Phase> {
    let timings = &run.timings;
    let reused = run.connection.reused;
    let literal_ip = matches!(run.request.url.host(), Some(Host::Ipv4(_) | Host::Ipv6(_)));
    let plain_http = run.request.url.scheme() == "http";
    let got_headers = matches!(run.outcome, RunOutcome::Completed(_));

    let mut cursor = Duration::ZERO;
    let mut connection_phase = |kind: PhaseKind, length: Option<Duration>, why: &'static str| {
        let state = match length {
            Some(length) => {
                let start = cursor;
                cursor += length;
                PhaseState::Measured { start, length }
            }
            None => PhaseState::Skipped(why),
        };
        Phase { kind, state }
    };

    let dns_why = if reused {
        "reused connection"
    } else if literal_ip {
        "no lookup needed (IP address)"
    } else {
        "not reached"
    };
    let tls_why = if reused {
        "reused connection"
    } else if plain_http {
        "not used (plain HTTP)"
    } else {
        "not reached"
    };
    let tcp_why = if reused {
        "reused connection"
    } else {
        "not reached"
    };

    let dns = connection_phase(PhaseKind::Dns, timings.dns, dns_why);
    let tcp = connection_phase(PhaseKind::Tcp, timings.tcp, tcp_why);
    let tls = connection_phase(PhaseKind::Tls, timings.tls, tls_why);

    let (waiting, download) = if got_headers {
        (
            PhaseState::Measured {
                start: timings.setup(),
                length: timings.waiting(),
            },
            PhaseState::Measured {
                start: timings.time_to_headers,
                length: timings.download(),
            },
        )
    } else {
        (
            PhaseState::Skipped("no response"),
            PhaseState::Skipped("no response"),
        )
    };

    vec![
        dns,
        tcp,
        tls,
        Phase {
            kind: PhaseKind::Waiting,
            state: waiting,
        },
        Phase {
            kind: PhaseKind::Download,
            state: download,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{ConnectionInfo, RequestSpec, ResponseSnapshot, RunError, Timings};
    use url::Url;

    fn ms(value: u64) -> Duration {
        Duration::from_millis(value)
    }

    fn run(url: &str, timings: Timings, reused: bool, completed: bool) -> RequestRun {
        RequestRun {
            request: RequestSpec::get(Url::parse(url).expect("valid URL")),
            timings,
            connection: ConnectionInfo {
                reused,
                ..ConnectionInfo::default()
            },
            outcome: if completed {
                RunOutcome::Completed(ResponseSnapshot {
                    decoded: None,
                    decoding_error: None,
                    status: 200,
                    http_version: "HTTP/1.1".to_owned(),
                    headers: Vec::new(),
                    body: Vec::new(),
                })
            } else {
                RunOutcome::Failed(RunError::Timeout)
            },
        }
    }

    fn measured(phase: &Phase) -> (Duration, Duration) {
        match phase.state {
            PhaseState::Measured { start, length } => (start, length),
            PhaseState::Skipped(why) => panic!("{:?} was skipped: {why}", phase.kind),
        }
    }

    #[test]
    fn a_fresh_https_request_has_five_back_to_back_phases() {
        let timings = Timings {
            dns: Some(ms(5)),
            tcp: Some(ms(20)),
            tls: Some(ms(40)),
            time_to_headers: ms(200),
            total: ms(260),
        };
        let all = phases(&run("https://example.test/", timings, false, true));

        let spans: Vec<_> = all.iter().map(measured).collect();
        assert_eq!(
            spans,
            vec![
                (ms(0), ms(5)),
                (ms(5), ms(20)),
                (ms(25), ms(40)),
                (ms(65), ms(135)),
                (ms(200), ms(60)),
            ]
        );
        // Each phase starts where the previous one ended, ending at the total.
        let (start, length) = spans[4];
        assert_eq!(start + length, ms(260));
    }

    #[test]
    fn a_reused_connection_skips_connection_phases_and_says_why() {
        let timings = Timings {
            time_to_headers: ms(80),
            total: ms(90),
            ..Timings::default()
        };
        let all = phases(&run("https://example.test/", timings, true, true));

        for phase in &all[..3] {
            assert_eq!(phase.state, PhaseState::Skipped("reused connection"));
        }
        assert_eq!(measured(&all[3]), (ms(0), ms(80)));
    }

    #[test]
    fn plain_http_to_an_ip_explains_the_missing_phases() {
        let timings = Timings {
            tcp: Some(ms(1)),
            time_to_headers: ms(10),
            total: ms(12),
            ..Timings::default()
        };
        let all = phases(&run("http://127.0.0.1:8080/", timings, false, true));

        assert_eq!(
            all[0].state,
            PhaseState::Skipped("no lookup needed (IP address)")
        );
        assert_eq!(all[2].state, PhaseState::Skipped("not used (plain HTTP)"));
        assert_eq!(measured(&all[1]), (ms(0), ms(1)));
    }

    #[test]
    fn a_failed_run_has_no_waiting_or_download() {
        let timings = Timings {
            dns: Some(ms(3)),
            total: ms(30),
            ..Timings::default()
        };
        let all = phases(&run("http://example.test/", timings, false, false));

        assert_eq!(all[3].state, PhaseState::Skipped("no response"));
        assert_eq!(all[4].state, PhaseState::Skipped("no response"));
        assert_eq!(all[1].state, PhaseState::Skipped("not reached"));
    }
}
