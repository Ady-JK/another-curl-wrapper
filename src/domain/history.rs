use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

use super::{FlowStop, RedirectFlow, RequestRun};

/// How many runs are kept. Older runs are dropped first.
pub const HISTORY_LIMIT: usize = 50;
/// Request and response body bytes retained by history, in addition to its count limit.
pub const HISTORY_BODY_BUDGET: usize = 64 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct HistoryEntry {
    /// Counts up from 1 for the whole session; shown as `#n`.
    pub number: u64,
    /// The editor tab (request) that produced the run.
    pub request_id: u64,
    pub run: RequestRun,
}

/// Bounded in-memory list of runs, newest first. Not persisted.
#[derive(Debug)]
pub struct RunHistory {
    entries: VecDeque<Arc<HistoryEntry>>,
    flows: HashMap<u64, RedirectFlow>,
    last_number: u64,
    body_budget: usize,
    body_bytes: usize,
}

impl Default for RunHistory {
    fn default() -> Self {
        Self::with_body_budget(HISTORY_BODY_BUDGET)
    }
}

impl RunHistory {
    pub fn new() -> Self {
        Self::default()
    }

    /// Keeps the newest run even when it alone exceeds the budget. This is a
    /// history retention policy, not a response download limit or an RSS limit.
    pub fn with_body_budget(bytes: usize) -> Self {
        Self {
            entries: VecDeque::new(),
            flows: HashMap::new(),
            last_number: 0,
            body_budget: bytes,
            body_bytes: 0,
        }
    }

    pub fn retained_body_bytes(&self) -> usize {
        self.body_bytes
    }

    /// Shares an immutable run with background consumers without copying bodies.
    pub fn share(&self, number: u64) -> Option<Arc<HistoryEntry>> {
        self.entries
            .iter()
            .find(|entry| entry.number == number)
            .cloned()
    }

    /// Records a run and returns its number.
    pub fn push(&mut self, request_id: u64, run: RequestRun) -> u64 {
        self.push_with_flow(request_id, run, None)
    }
    pub fn flow(&self, number: u64) -> Option<&RedirectFlow> {
        self.flows.get(&number)
    }
    pub fn mark_redirect_stop(&mut self, number: u64, stop: FlowStop) {
        if let Some(flow) = self.flows.get_mut(&number) {
            if flow.hops.last().is_some_and(|h| h.next.is_some())
                && matches!(stop, FlowStop::Canceled | FlowStop::Limit)
            {
                flow.stop = stop;
            }
        }
    }
    /// The prefix is captured before the next network call, so body eviction cannot break a route.
    pub fn push_with_flow(
        &mut self,
        request_id: u64,
        run: RequestRun,
        prefix: Option<RedirectFlow>,
    ) -> u64 {
        self.last_number += 1;
        let number = self.last_number;
        let flow = RedirectFlow::record(request_id, number, &run, prefix);
        self.body_bytes = self.body_bytes.saturating_add(body_bytes(&run));
        self.entries.push_front(Arc::new(HistoryEntry {
            number,
            request_id,
            run,
        }));
        while self.entries.len() > 1
            && (self.entries.len() > HISTORY_LIMIT || self.body_bytes > self.body_budget)
        {
            if let Some(oldest) = self.entries.pop_back() {
                self.body_bytes = self.body_bytes.saturating_sub(body_bytes(&oldest.run));
            }
        }
        self.flows
            .retain(|n, _| self.entries.iter().any(|e| e.number == *n));
        self.flows.insert(number, flow);
        number
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// All runs, newest first.
    pub fn entries(&self) -> impl Iterator<Item = &HistoryEntry> {
        self.entries.iter().map(Arc::as_ref)
    }

    pub fn get(&self, number: u64) -> Option<&HistoryEntry> {
        self.entries
            .iter()
            .map(Arc::as_ref)
            .find(|entry| entry.number == number)
    }

    /// The most recent run of one request.
    pub fn newest_for(&self, request_id: u64) -> Option<&HistoryEntry> {
        self.entries
            .iter()
            .map(Arc::as_ref)
            .find(|entry| entry.request_id == request_id)
    }

    /// The run of the same request just before `number`.
    pub fn previous(&self, number: u64) -> Option<&HistoryEntry> {
        self.neighbor(number, true)
    }

    /// The nearest run of the same request: older when `older`, otherwise newer.
    pub fn neighbor(&self, number: u64, older: bool) -> Option<&HistoryEntry> {
        let current = self.get(number)?;
        let mut same_request = self
            .entries
            .iter()
            .map(Arc::as_ref)
            .filter(|entry| entry.request_id == current.request_id);
        if older {
            same_request.find(|entry| entry.number < number)
        } else {
            same_request.rfind(|entry| entry.number > number)
        }
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.flows.clear();
        self.body_bytes = 0;
    }
}

fn body_bytes(run: &RequestRun) -> usize {
    let request = run
        .request
        .body
        .as_ref()
        .map_or(0, Vec::len)
        .saturating_add(
            run.request
                .upload
                .as_ref()
                .map_or(0, |u| u.retained_bytes()),
        );
    let response = match &run.outcome {
        super::RunOutcome::Completed(response) => response
            .body
            .len()
            .saturating_add(response.decoded.as_ref().map_or(0, |d| d.body.len())),
        _ => 0,
    };
    request.saturating_add(response)
}

#[cfg(test)]
mod tests {
    use url::Url;

    use super::*;
    use crate::domain::{ConnectionInfo, RequestSpec, RunError, RunOutcome, Timings};

    fn run() -> RequestRun {
        RequestRun {
            request: RequestSpec::get(Url::parse("http://h/").expect("valid URL")),
            timings: Timings::default(),
            connection: ConnectionInfo::default(),
            outcome: RunOutcome::Failed(RunError::Timeout),
        }
    }

    #[test]
    fn numbers_count_up_and_newest_comes_first() {
        let mut history = RunHistory::new();
        assert_eq!(history.push(1, run()), 1);
        assert_eq!(history.push(1, run()), 2);

        let numbers: Vec<u64> = history.entries().map(|entry| entry.number).collect();
        assert_eq!(numbers, vec![2, 1]);
    }

    #[test]
    fn oldest_runs_are_dropped_past_the_limit() {
        let mut history = RunHistory::new();
        for _ in 0..HISTORY_LIMIT + 5 {
            history.push(1, run());
        }

        assert_eq!(history.len(), HISTORY_LIMIT);
        assert!(history.get(1).is_none());
        assert!(history.get(HISTORY_LIMIT as u64 + 5).is_some());
    }

    #[test]
    fn previous_skips_runs_of_other_requests() {
        let mut history = RunHistory::new();
        history.push(1, run()); // #1
        history.push(2, run()); // #2
        history.push(1, run()); // #3

        assert_eq!(history.previous(3).map(|entry| entry.number), Some(1));
        assert!(history.previous(2).is_none());
    }

    #[test]
    fn neighbor_walks_both_directions_within_one_request() {
        let mut history = RunHistory::new();
        history.push(1, run()); // #1
        history.push(2, run()); // #2
        history.push(1, run()); // #3

        assert_eq!(history.neighbor(1, false).map(|e| e.number), Some(3));
        assert_eq!(history.neighbor(3, true).map(|e| e.number), Some(1));
        assert!(history.neighbor(3, false).is_none());
    }

    #[test]
    fn newest_for_finds_the_latest_run_of_a_request() {
        let mut history = RunHistory::new();
        history.push(1, run());
        history.push(2, run());
        history.push(1, run());

        assert_eq!(history.newest_for(1).map(|entry| entry.number), Some(3));
        assert_eq!(history.newest_for(2).map(|entry| entry.number), Some(2));
        assert!(history.newest_for(9).is_none());
    }

    #[test]
    fn evicts_old_payloads_under_the_byte_budget_and_keeps_the_latest() {
        let mut history = RunHistory::with_body_budget(8);
        let mut large = run();
        large.request.body = Some(vec![0; 5]);
        let first = history.push(1, large.clone());
        let second = history.push(1, large);
        assert!(history.get(first).is_none());
        assert!(history.get(second).is_some());
        assert_eq!(history.retained_body_bytes(), 5);
    }

    #[test]
    fn a_single_large_run_remains_available_and_clear_releases_its_accounting() {
        let mut history = RunHistory::with_body_budget(4);
        let mut large = run();
        large.request.body = Some(vec![0; 8]);
        let number = history.push(1, large);
        assert!(history.get(number).is_some());
        assert_eq!(history.retained_body_bytes(), 8);
        history.clear();
        assert_eq!(history.retained_body_bytes(), 0);
        assert!(history.is_empty());
    }

    #[test]
    fn shared_runs_stay_available_for_background_work_after_eviction() {
        let mut history = RunHistory::with_body_budget(1);
        let mut first = run();
        first.request.body = Some(vec![42]);
        let number = history.push(1, first);
        let shared = history.share(number).unwrap();
        let shared_again = history.share(number).unwrap();
        assert!(
            Arc::ptr_eq(&shared, &shared_again),
            "background work must not copy payloads"
        );
        let mut next = run();
        next.request.body = Some(vec![43]);
        history.push(1, next);
        assert!(history.get(number).is_none());
        assert_eq!(shared.run.request.body.as_deref(), Some([42].as_slice()));
    }

    #[test]
    fn both_request_and_response_bytes_count_toward_retention() {
        let mut history = RunHistory::with_body_budget(8);
        let mut completed = run();
        completed.request.body = Some(vec![0; 2]);
        completed.outcome = RunOutcome::Completed(crate::domain::ResponseSnapshot {
            decoded: Some(crate::domain::DecodedBody {
                encoding: "gzip".into(),
                body: vec![0; 2],
                duration: std::time::Duration::ZERO,
            }),
            decoding_error: None,
            status: 200,
            http_version: "HTTP/1.1".into(),
            headers: Vec::new(),
            body: vec![0; 4],
        });
        let first = history.push(1, completed.clone());
        assert_eq!(history.retained_body_bytes(), 8);
        history.push(1, completed);
        assert_eq!(history.len(), 1);
        assert!(history.get(first).is_none());
        assert_eq!(history.retained_body_bytes(), 8);
    }
}
