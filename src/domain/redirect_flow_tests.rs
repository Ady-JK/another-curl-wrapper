use super::*;
use crate::domain::{
    ConnectionInfo, Header, Method, RequestRun, RequestSpec, ResponseSnapshot, RunError,
    RunOutcome, Timings,
};
use std::time::Duration;
use url::Url;
fn run(path: &str, status: u16, next: Option<&str>) -> RequestRun {
    RequestRun {
        request: RequestSpec::get(Url::parse(&format!("http://127.0.0.1{path}")).unwrap()),
        timings: Timings {
            total: Duration::from_millis(2),
            ..Default::default()
        },
        connection: ConnectionInfo::default(),
        outcome: RunOutcome::Completed(ResponseSnapshot {
            status,
            http_version: "HTTP/1.1".into(),
            headers: next
                .map(|value| Header {
                    name: "Location".into(),
                    value: value.into(),
                })
                .into_iter()
                .collect(),
            body: vec![],
            decoded: None,
            decoding_error: None,
        }),
    }
}
#[test]
fn complete_flow_survives_body_eviction_and_keeps_measured_hops() {
    let mut h = RunHistory::with_body_budget(1);
    let a = h.push(7, run("/start", 302, Some("/middle")));
    let prefix = h.flow(a).unwrap().clone();
    let b = h.push_with_flow(7, run("/middle", 307, Some("/end")), Some(prefix));
    let mut final_run = run("/end", 200, None);
    if let RunOutcome::Completed(r) = &mut final_run.outcome {
        r.body = vec![1; 2];
    }
    let c = h.push_with_flow(7, final_run, h.flow(b).cloned());
    assert!(h.get(a).is_none() && h.get(b).is_none());
    let flow = h.flow(c).unwrap();
    assert_eq!(
        flow.hops.iter().map(|s| s.url.as_str()).collect::<Vec<_>>(),
        vec![
            "http://127.0.0.1/start",
            "http://127.0.0.1/middle",
            "http://127.0.0.1/end"
        ]
    );
    assert_eq!(flow.followed(), 2);
    assert_eq!(flow.total_time, Duration::from_millis(6));
    assert_eq!(flow.stop, FlowStop::Complete);
    assert_eq!(flow.hops[0].status, Some(302));
    assert_eq!(flow.hops[2].status, Some(200));
}
#[test]
fn manual_branches_new_sends_and_foreign_requests_stay_separate() {
    let mut h = RunHistory::new();
    let a = h.push(1, run("/a", 302, Some("/b")));
    let b = h.push_with_flow(1, run("/b", 200, None), h.flow(a).cloned());
    let c = h.push_with_flow(1, run("/b", 200, None), h.flow(a).cloned());
    assert_eq!(h.flow(b).unwrap().followed(), 1);
    assert_eq!(h.flow(c).unwrap().hops.len(), 2);
    let fresh = h.push(1, run("/fresh", 200, None));
    assert_eq!(h.flow(fresh).unwrap().hops.len(), 1);
    let foreign = h.push_with_flow(2, run("/other", 200, None), h.flow(a).cloned());
    assert_eq!(h.flow(foreign).unwrap().followed(), 0);
}
#[test]
fn a_captured_prefix_survives_eviction_while_the_next_request_is_pending() {
    let mut h = RunHistory::new();
    let first = h.push(1, run("/a", 302, Some("/b")));
    let prefix = h.flow(first).cloned();
    for _ in 0..HISTORY_LIMIT {
        h.push(2, run("/other", 200, None));
    }
    assert!(h.flow(first).is_none());
    let last = h.push_with_flow(1, run("/b", 200, None), prefix);
    assert!(h.flow(last).unwrap().hops[0].url.ends_with("/a"));
    h.clear();
    assert!(h.flow(last).is_none());
}
#[test]
fn stopped_flows_do_not_claim_a_final_destination() {
    let mut h = RunHistory::new();
    let a = h.push(1, run("/a", 302, Some("/b")));
    assert_eq!(h.flow(a).unwrap().stop, FlowStop::Paused);
    h.mark_redirect_stop(a, FlowStop::Canceled);
    assert_eq!(h.flow(a).unwrap().stop, FlowStop::Canceled);
    let blocked = h.push(1, run("/bad", 302, Some("file:///private/file")));
    assert!(matches!(
        h.flow(blocked).unwrap().stop,
        FlowStop::Blocked(_)
    ));
    let mut failed = run("/b", 200, None);
    failed.outcome = RunOutcome::Failed(RunError::Timeout);
    let failure = h.push_with_flow(1, failed, h.flow(a).cloned());
    assert!(matches!(h.flow(failure).unwrap().stop, FlowStop::Failed(_)));
    assert_eq!(h.flow(failure).unwrap().hops.last().unwrap().status, None);
    assert_eq!(h.flow(failure).unwrap().hops.len(), 2);
}
#[test]
fn automatic_limit_counts_manual_prefix_and_bounded_metadata_marks_omissions() {
    let mut h = RunHistory::new();
    let mut n = h.push(1, run("/0", 302, Some("/1")));
    for _ in 0..MAX_REDIRECTS {
        n = h.push_with_flow(1, run("/next", 302, Some("/next")), h.flow(n).cloned());
    }
    assert!(!h.flow(n).unwrap().can_auto_follow());
    h.mark_redirect_stop(n, FlowStop::Limit);
    assert_eq!(h.flow(n).unwrap().stop, FlowStop::Limit);
    for _ in 0..200 {
        n = h.push_with_flow(1, run("/next", 302, Some("/next")), h.flow(n).cloned());
    }
    let flow = h.flow(n).unwrap();
    assert_eq!(flow.followed(), MAX_REDIRECTS + 200);
    assert!(flow.hops.len() <= 64);
    assert!(flow.omitted > 0);
    assert!(flow.hops[0].url.ends_with("/0"));
    let path = format!("/{}", "界".repeat(20000));
    let n = h.push(3, run(&path, 200, None));
    assert!(h.flow(n).unwrap().hops[0].url_truncated);
    assert!(h.flow(n).unwrap().hops[0].url.len() <= 16 * 1024);
}
#[test]
fn inspection_tracks_cross_origin_downgrade_and_method_without_request_payloads() {
    let mut r = run("/submit", 302, Some("http://127.0.0.2/end"));
    r.request.method = Method::Post;
    r.request.body = Some(vec![42; 1024]);
    let mut h = RunHistory::new();
    let n = h.push(1, r);
    let target = h.flow(n).unwrap().hops[0].next.as_ref().unwrap();
    assert_eq!(target.method, Method::Get);
    assert!(target.cross_origin);
    assert!(!target.downgrades_to_http);
}

#[test]
fn hop_phase_evidence_survives_body_eviction_and_preserves_skip_reasons() {
    let mut h = RunHistory::with_body_budget(1);
    let mut first = run("/start", 302, Some("/end"));
    first.timings = Timings {
        tcp: Some(Duration::from_millis(1)),
        time_to_headers: Duration::from_millis(4),
        total: Duration::from_millis(6),
        ..Default::default()
    };
    let number = h.push(1, first);
    let mut last = run("/end", 200, None);
    if let RunOutcome::Completed(r) = &mut last.outcome {
        r.body = vec![1; 2];
    }
    let last = h.push_with_flow(1, last, h.flow(number).cloned());
    assert!(h.get(number).is_none());
    let first = &h.flow(last).unwrap().hops[0];
    assert_eq!(first.http_version.as_deref(), Some("HTTP/1.1"));
    assert!(!first.reused);
    assert_eq!(
        first.phases[0].state,
        PhaseState::Skipped("no lookup needed (IP address)")
    );
    assert_eq!(
        first.phases[2].state,
        PhaseState::Skipped("not used (plain HTTP)")
    );
    assert_eq!(
        first.phases[3].state,
        PhaseState::Measured {
            start: Duration::from_millis(1),
            length: Duration::from_millis(3)
        }
    );
    assert_eq!(
        first.phases[4].state,
        PhaseState::Measured {
            start: Duration::from_millis(4),
            length: Duration::from_millis(2)
        }
    );
}
#[test]
fn failed_hop_never_invents_waiting_or_download_measurements() {
    let mut h = RunHistory::new();
    let mut failed = run("/fail", 200, None);
    failed.outcome = RunOutcome::Failed(RunError::Timeout);
    let n = h.push(1, failed);
    let step = &h.flow(n).unwrap().hops[0];
    assert!(step.http_version.is_none());
    assert_eq!(step.phases[3].state, PhaseState::Skipped("no response"));
    assert_eq!(step.phases[4].state, PhaseState::Skipped("no response"));
}
