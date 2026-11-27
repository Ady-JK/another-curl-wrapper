//! Body-free, bounded redirect routes retained with response history, never persisted.
use super::{
    MAX_REDIRECTS, Method, Phase, RedirectInspection, RequestRun, RunOutcome, inspect_redirect,
    phases,
};
use std::{sync::Arc, time::Duration};
const MAX_HOPS: usize = 64;
const MAX_TEXT: usize = 16 * 1024;
const MAX_FLOW_TEXT: usize = 128 * 1024;
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FlowStop {
    Complete,
    Paused,
    Blocked(String),
    Failed(String),
    Limit,
    Canceled,
}
#[derive(Debug, Clone)]
pub struct FlowTarget {
    pub url: String,
    pub url_truncated: bool,
    pub method: Method,
    pub cross_origin: bool,
    pub downgrades_to_http: bool,
}
#[derive(Debug, Clone)]
pub struct RedirectStep {
    pub number: u64,
    pub ordinal: usize,
    pub url: String,
    pub url_truncated: bool,
    pub method: Method,
    pub status: Option<u16>,
    pub elapsed: Duration,
    pub phases: Vec<Phase>,
    pub http_version: Option<String>,
    pub reused: bool,
    pub next: Option<FlowTarget>,
}
#[derive(Debug, Clone)]
pub struct RedirectFlow {
    pub request_id: u64,
    pub hops: Vec<Arc<RedirectStep>>,
    pub total_requests: usize,
    pub total_time: Duration,
    pub omitted: usize,
    pub stop: FlowStop,
}
impl RedirectFlow {
    pub fn followed(&self) -> usize {
        self.total_requests.saturating_sub(1)
    }
    pub fn can_auto_follow(&self) -> bool {
        self.followed() < MAX_REDIRECTS
    }
    pub(super) fn record(
        request_id: u64,
        number: u64,
        run: &RequestRun,
        prefix: Option<Self>,
    ) -> Self {
        let mut flow = prefix
            .filter(|p| {
                p.request_id == request_id && p.hops.last().is_some_and(|h| h.number < number)
            })
            .unwrap_or_else(|| Self {
                request_id,
                hops: vec![],
                total_requests: 0,
                total_time: Duration::ZERO,
                omitted: 0,
                stop: FlowStop::Complete,
            });
        let (next, stop) = match inspect_redirect(run) {
            RedirectInspection::Ready(target) => {
                let (url, url_truncated) = bounded(target.url.as_str());
                (
                    Some(FlowTarget {
                        url,
                        url_truncated,
                        method: target.method,
                        cross_origin: target.cross_origin,
                        downgrades_to_http: target.downgrades_to_http,
                    }),
                    FlowStop::Paused,
                )
            }
            RedirectInspection::Blocked(error) => {
                (None, FlowStop::Blocked(bounded(&error.to_string()).0))
            }
            RedirectInspection::NotRedirect => (
                None,
                match &run.outcome {
                    RunOutcome::Completed(_) => FlowStop::Complete,
                    RunOutcome::Failed(e) => FlowStop::Failed(bounded(&e.to_string()).0),
                },
            ),
        };
        flow.total_requests += 1;
        flow.total_time = flow.total_time.saturating_add(run.timings.total);
        let (url, url_truncated) = bounded(run.request.url.as_str());
        flow.hops.push(Arc::new(RedirectStep {
            number,
            ordinal: flow.total_requests,
            url,
            url_truncated,
            method: run.request.method,
            status: match &run.outcome {
                RunOutcome::Completed(r) => Some(r.status),
                _ => None,
            },
            elapsed: run.timings.total,
            phases: phases(run),
            http_version: match &run.outcome {
                RunOutcome::Completed(r) => Some(r.http_version.clone()),
                _ => None,
            },
            reused: run.connection.reused,
            next,
        }));
        flow.stop = stop;
        // Preserve original and latest targets even in a very long manual walk.
        while flow.hops.len() > MAX_HOPS || flow.text_bytes() > MAX_FLOW_TEXT {
            if flow.hops.len() <= 2 {
                break;
            }
            flow.hops.remove(1);
            flow.omitted += 1;
        }
        flow
    }
    fn text_bytes(&self) -> usize {
        self.hops
            .iter()
            .map(|h| h.url.len() + h.next.as_ref().map_or(0, |n| n.url.len()))
            .sum()
    }
}
fn bounded(text: &str) -> (String, bool) {
    let mut end = text.len().min(MAX_TEXT);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    (text[..end].to_owned(), end < text.len())
}
