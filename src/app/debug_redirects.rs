//! Local-only native redirect controller checks.
use super::{AcwApp, request::ResponseTab};
use acw::domain::{FlowStop, Method};
use gpui::Context;
impl AcwApp {
    pub(super) fn debug_redirect_step(
        &mut self,
        name: &str,
        arg: &str,
        cx: &mut Context<Self>,
    ) -> bool {
        match name {
            "flowprepare" => {
                let url = url::Url::parse(arg).unwrap();
                assert_eq!(url.host_str(), Some("127.0.0.1"));
                let url = arg.to_owned();
                self.with_window(cx, move |this, w, cx| {
                    this.new_request(w, cx);
                    this.active_draft()
                        .url
                        .clone()
                        .update(cx, |f, cx| f.set_text(&url, cx));
                });
            }
            "flowpost" => {
                self.set_method(self.active, Method::Post, cx);
                self.active_draft()
                    .body
                    .clone()
                    .update(cx, |f, cx| f.set_text("fixture-body", cx));
            }
            "flowassert" => {
                let (state, hops) = arg.split_once(',').unwrap();
                let hops = hops.parse::<usize>().unwrap();
                let entry = self.history.newest_for(self.active).unwrap();
                let flow = self.history.flow(entry.number).unwrap();
                assert_eq!(flow.followed(), hops);
                assert_eq!(flow.total_requests, hops + 1);
                let right = match state {
                    "complete" => flow.stop == FlowStop::Complete,
                    "paused" => flow.stop == FlowStop::Paused,
                    "limit" => flow.stop == FlowStop::Limit,
                    "blocked" => matches!(flow.stop, FlowStop::Blocked(_)),
                    "failed" => matches!(flow.stop, FlowStop::Failed(_)),
                    "canceled" => flow.stop == FlowStop::Canceled,
                    _ => false,
                };
                assert!(right, "incorrect redirect stop state");
                assert_eq!(flow.hops[0].url, self.active_draft().url.read(cx).text());
                assert!(self.active_draft().in_flight.is_none());
                self.set_response_tab(self.active, ResponseTab::Redirects, cx);
                eprintln!("ACW_REDIRECT_FLOW_{state}_{hops}_OK");
            }
            "flowtogglecheck" => {
                let count = self.history.len();
                self.toggle_follow_redirects(self.active, cx);
                assert_eq!(self.history.len(), count);
                assert!(self.active_draft().in_flight.is_none());
                eprintln!("ACW_REDIRECT_TOGGLE_NO_SEND_OK");
            }
            "flowinspect" => {
                let number = self.history.newest_for(self.active).unwrap().number;
                let first = self.history.flow(number).unwrap().hops[0].number;
                let count = self.history.len();
                self.inspect_redirect_hop(number, first, cx);
                assert_eq!(self.history.len(), count);
                assert!(self.active_draft().in_flight.is_none());
            }
            "flowinspectcheck" => {
                let draft = self.active_draft();
                assert_eq!(draft.response_tab, ResponseTab::Body);
                let anchor = draft.flow_anchor.unwrap();
                assert_eq!(self.history.flow(anchor).unwrap().followed(), 3);
                assert_ne!(draft.shown_run, Some(anchor));
                eprintln!("ACW_REDIRECT_INSPECT_NO_SEND_OK");
            }
            "flowcancel" => {
                assert!(self.active_draft().in_flight.is_some());
                self.cancel_active(cx);
            }
            "flowrestore" => {
                assert!(self.active_draft().follow_redirects);
                assert!(self.history.is_empty());
                assert!(self.active_draft().flow_anchor.is_none());
                eprintln!("ACW_REDIRECT_PREFERENCE_ONLY_RESTART_OK");
            }
            _ => return false,
        }
        true
    }
}
