//! Formatting runs off-thread and never sends; stale results cannot replace newer edits.
use super::AcwApp;
use gpui::{AppContext, Context};
#[derive(Default)]
pub(super) struct BodyFormatState {
    pub pending: Option<u64>,
    pub generation: u64,
    pub undo: Option<(u64, String, String)>,
}
impl BodyFormatState {
    pub fn cancel(&mut self) {
        self.generation += 1;
        self.pending = None;
        self.undo = None;
    }
}
impl AcwApp {
    pub(super) fn format_request_body(&mut self, cx: &mut Context<Self>) {
        if self.projects.active.is_none()
            || self.open_tabs.is_empty()
            || self.projects.overview
            || self.body_format.pending.is_some()
        {
            return;
        }
        let id = self.active;
        let text = self.active_draft().body.read(cx).text();
        if text.len() > acw::format::MAX_PRETTY_BYTES {
            self.show_toast(
                "Formatting supports JSON up to 2 MiB. The body is unchanged.",
                cx,
            );
            return;
        }
        let source = text.to_owned();
        let original = source.clone();
        self.body_format.generation += 1;
        let generation = self.body_format.generation;
        self.body_format.pending = Some(id);
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { acw::format::format_request_json(&source) })
                .await;
            this.update(cx, |this, cx| {
                if this.body_format.generation != generation {
                    return;
                }
                this.body_format.pending = None;
                if !this
                    .draft(id)
                    .is_some_and(|d| d.body.read(cx).text() == original)
                {
                    this.show_toast("Body changed while formatting. Newer edits were kept.", cx);
                    cx.notify();
                    return;
                }
                match result {
                    Ok(formatted) => {
                        if formatted != original {
                            this.body_format.undo = Some((id, original, formatted.clone()));
                            this.draft(id)
                                .unwrap()
                                .body
                                .clone()
                                .update(cx, |f, cx| f.set_text(&formatted, cx));
                            this.body_changed(id, cx);
                            this.mark_dirty(cx);
                        }
                        this.show_toast("JSON formatted · request not sent", cx);
                    }
                    Err(error) => this.show_toast(error, cx),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
    pub(super) fn undo_body_format(&mut self, cx: &mut Context<Self>) {
        if !self
            .body_format
            .undo
            .as_ref()
            .is_some_and(|(id, _, _)| *id == self.active)
        {
            return;
        }
        let Some((id, before, after)) = self.body_format.undo.take() else {
            return;
        };
        if !self
            .draft(id)
            .is_some_and(|d| d.body.read(cx).text() == after)
        {
            self.show_toast(
                "The body changed; formatting undo is no longer available.",
                cx,
            );
            return;
        }
        self.draft(id)
            .unwrap()
            .body
            .clone()
            .update(cx, |f, cx| f.set_text(&before, cx));
        self.body_changed(id, cx);
        self.mark_dirty(cx);
        self.show_toast("Formatting undone", cx);
    }
}
