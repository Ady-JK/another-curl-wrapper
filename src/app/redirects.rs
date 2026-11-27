//! Redirect inspection selects existing responses; it never resends them.
use super::{
    AcwApp,
    request::{RequestDraft, ResponseTab},
};
use gpui::Context;
impl AcwApp {
    pub(super) fn redirect_flow_number(&self, draft: &RequestDraft, shown: u64) -> u64 {
        draft
            .flow_anchor
            .filter(|n| {
                self.history.flow(*n).is_some_and(|f| {
                    f.request_id == draft.id && f.hops.iter().any(|h| h.number == shown)
                })
            })
            .unwrap_or(shown)
    }
    pub(super) fn inspect_redirect_hop(
        &mut self,
        anchor: u64,
        number: u64,
        cx: &mut Context<Self>,
    ) {
        let id = self.active;
        if self.history.get(number).is_none_or(|e| e.request_id != id)
            || !self
                .history
                .flow(anchor)
                .is_some_and(|f| f.request_id == id && f.hops.iter().any(|h| h.number == number))
        {
            return;
        }
        self.show_run(id, number, cx);
        if let Some(draft) = self.draft_mut(id) {
            draft.flow_anchor = Some(anchor);
            draft.response_tab = ResponseTab::Body;
        }
        cx.notify();
    }
}
