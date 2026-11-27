//! Prepare response text on a worker and atomically display the requested run.
use std::sync::Arc;

use acw::{
    domain::RunOutcome,
    format::{BodyPresentation, present_shared},
};
use gpui::{AppContext, Context};

use super::AcwApp;
use super::request::BodyViewMode;

impl AcwApp {
    pub(super) fn show_run(&mut self, id: u64, number: u64, cx: &mut Context<Self>) {
        let Some(entry) = self.history.share(number) else {
            return;
        };
        let Some(draft) = self.draft_mut(id) else {
            return;
        };
        // Dropping the previous task prevents a slow, stale presentation from
        // replacing a run selected more recently.
        draft.presentation_task = None;
        draft.flow_anchor = Some(number);
        draft.pending_run = Some(number);
        let mode = draft.body_view;
        if matches!(entry.run.outcome, RunOutcome::Failed(_)) {
            self.finish_presentation(id, number, mode, None, cx);
            return;
        }
        let cancel = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let guard = cancel.clone();
        let prepare = cx.background_spawn(async move {
            match &entry.run.outcome {
                RunOutcome::Completed(_) => {
                    present_shared(entry.clone(), mode == BodyViewMode::Raw, &guard)
                        .ok()
                        .map(Arc::new)
                }
                RunOutcome::Failed(_) => None,
            }
        });
        let task = cx.spawn(async move |this, cx| {
            let body = prepare.await;
            this.update(cx, |this, cx| {
                this.finish_presentation(id, number, mode, body, cx)
            })
            .ok();
        });
        if let Some(draft) = self.draft_mut(id) {
            draft.presentation_task = Some(super::worker::CancellableWork {
                cancel,
                _task: task,
            });
        }
    }

    fn finish_presentation(
        &mut self,
        id: u64,
        number: u64,
        mode: BodyViewMode,
        body: Option<Arc<BodyPresentation>>,
        cx: &mut Context<Self>,
    ) {
        if self.history.get(number).is_none() {
            return;
        }
        let Some(draft) = self.draft_mut(id) else {
            return;
        };
        if draft.pending_run != Some(number) || draft.body_view != mode {
            return;
        }
        draft.shown_run = Some(number);
        draft.shown_body = body;
        draft.shown_body_view = mode;
        draft.pending_run = None;
        draft.presentation_task = None;
        if self.active == id {
            self.body_cursor = 0;
            self.find_current = 0;
            self.body_navigation = Default::default();
            self.body_scroll = gpui::UniformListScrollHandle::new();
        }
        cx.notify();
    }

    pub(super) fn set_body_view(&mut self, mode: BodyViewMode, cx: &mut Context<Self>) {
        let id = self.active;
        let draft = self.active_draft();
        if draft.body_view == mode {
            return;
        }
        let number = draft.pending_run.or(draft.shown_run);
        let anchor = draft.flow_anchor;
        if let Some(draft) = self.draft_mut(id) {
            draft.body_view = mode;
        }
        if let Some(number) = number {
            self.show_run(id, number, cx);
            if let Some(draft) = self.draft_mut(id) {
                draft.flow_anchor = anchor;
            }
        }
        cx.notify();
    }
}
