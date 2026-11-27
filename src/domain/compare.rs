use std::time::Duration;

use super::RequestRun;

/// Which part of a run explains most of a timing change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Unchanged,
    /// DNS, TCP, or TLS.
    Connecting,
    /// Sending the request and waiting for the first response byte.
    Waiting,
    Download,
    Spread,
}

impl Verdict {
    /// One plain-language sentence for the comparison panel.
    pub fn sentence(self) -> &'static str {
        match self {
            Self::Unchanged => "No meaningful timing change.",
            Self::Connecting => "Most of the change is in connecting (DNS, TCP, TLS).",
            Self::Waiting => {
                "Most of the change is waiting for the first byte (server plus network)."
            }
            Self::Download => "Most of the change is in the download.",
            Self::Spread => "The change is spread across phases.",
        }
    }
}

/// Timing differences between two runs, in whole milliseconds (after minus before).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Comparison {
    pub before_total: Duration,
    pub after_total: Duration,
    pub total_delta_ms: i64,
    pub setup_delta_ms: i64,
    pub waiting_delta_ms: i64,
    pub download_delta_ms: i64,
    /// One run reused a connection and the other opened a new one.
    pub reuse_differs: bool,
    pub verdict: Verdict,
}

/// Changes smaller than this, or than `NOISE_FRACTION` of the earlier total, are noise.
const NOISE_FLOOR_MS: i64 = 10;
const NOISE_FRACTION: f64 = 0.05;
/// Share of the movement that must sit in one phase to blame that phase.
const DOMINANT_SHARE: f64 = 0.7;

pub fn compare(before: &RequestRun, after: &RequestRun) -> Comparison {
    let (b, a) = (&before.timings, &after.timings);

    let total_delta_ms = delta_ms(b.total, a.total);
    let setup_delta_ms = delta_ms(b.setup(), a.setup());
    let waiting_delta_ms = delta_ms(b.waiting(), a.waiting());
    let download_delta_ms = delta_ms(b.download(), a.download());

    Comparison {
        before_total: b.total,
        after_total: a.total,
        total_delta_ms,
        setup_delta_ms,
        waiting_delta_ms,
        download_delta_ms,
        reuse_differs: before.connection.reused != after.connection.reused,
        verdict: verdict(
            b.total,
            total_delta_ms,
            [setup_delta_ms, waiting_delta_ms, download_delta_ms],
        ),
    }
}

fn delta_ms(before: Duration, after: Duration) -> i64 {
    after.as_millis() as i64 - before.as_millis() as i64
}

fn verdict(before_total: Duration, total: i64, phases: [i64; 3]) -> Verdict {
    let noise = NOISE_FLOOR_MS.max((before_total.as_millis() as f64 * NOISE_FRACTION) as i64);
    if total.abs() <= noise {
        return Verdict::Unchanged;
    }

    let movement: i64 = phases.iter().map(|delta| delta.abs()).sum();
    if movement == 0 {
        return Verdict::Unchanged;
    }
    let dominant = |index: usize| phases[index].abs() as f64 / movement as f64 >= DOMINANT_SHARE;

    if dominant(0) {
        Verdict::Connecting
    } else if dominant(1) {
        Verdict::Waiting
    } else if dominant(2) {
        Verdict::Download
    } else {
        Verdict::Spread
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{ConnectionInfo, RequestSpec, RunError, RunOutcome, Timings};
    use url::Url;

    fn ms(value: u64) -> Duration {
        Duration::from_millis(value)
    }

    /// A run made of `setup` (as TCP), `waiting`, and `download` milliseconds.
    fn run(setup: u64, waiting: u64, download: u64, reused: bool) -> RequestRun {
        RequestRun {
            request: RequestSpec::get(Url::parse("http://h/").expect("valid URL")),
            timings: Timings {
                tcp: (setup > 0).then(|| ms(setup)),
                time_to_headers: ms(setup + waiting),
                total: ms(setup + waiting + download),
                ..Timings::default()
            },
            connection: ConnectionInfo {
                reused,
                ..ConnectionInfo::default()
            },
            outcome: RunOutcome::Failed(RunError::Timeout),
        }
    }

    #[test]
    fn deltas_are_after_minus_before() {
        let result = compare(&run(20, 580, 84, false), &run(20, 120, 44, false));
        assert_eq!(result.total_delta_ms, -500);
        assert_eq!(result.setup_delta_ms, 0);
        assert_eq!(result.waiting_delta_ms, -460);
        assert_eq!(result.download_delta_ms, -40);
    }

    #[test]
    fn change_while_waiting_is_blamed_on_waiting() {
        let result = compare(&run(20, 580, 84, false), &run(20, 120, 44, false));
        assert_eq!(result.verdict, Verdict::Waiting);
    }

    #[test]
    fn change_while_connecting_is_blamed_on_connecting() {
        let result = compare(&run(300, 100, 50, false), &run(20, 100, 50, false));
        assert_eq!(result.verdict, Verdict::Connecting);
    }

    #[test]
    fn change_in_download_is_blamed_on_the_download() {
        let result = compare(&run(0, 100, 50, true), &run(0, 102, 548, true));
        assert_eq!(result.verdict, Verdict::Download);
    }

    #[test]
    fn mixed_change_is_spread() {
        let result = compare(&run(0, 100, 100, true), &run(0, 200, 200, true));
        assert_eq!(result.verdict, Verdict::Spread);
    }

    #[test]
    fn tiny_change_is_noise() {
        let result = compare(&run(0, 100, 100, true), &run(0, 104, 101, true));
        assert_eq!(result.verdict, Verdict::Unchanged);
    }

    #[test]
    fn reuse_difference_is_reported() {
        assert!(compare(&run(30, 100, 10, false), &run(0, 100, 10, true)).reuse_differs);
        assert!(!compare(&run(0, 100, 10, true), &run(0, 100, 10, true)).reuse_differs);
    }
}
