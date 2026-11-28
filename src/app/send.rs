//! Sending, cancelling, and browsing the runs a request has produced.

use std::time::Instant;

use acw::backend::HttpBackend;
use acw::domain::{
    FlowStop, MAX_REDIRECTS, Redirect, RedirectFlow, RedirectInspection, RequestRun, RequestSpec,
    classify, inspect_redirect,
};
use acw::export::try_to_curl;
use gpui::{AppContext, ClipboardItem, Context};

use super::AcwApp;
use super::request::InFlight;

impl AcwApp {
    pub(super) fn send_active(&mut self, cx: &mut Context<Self>) {
        if self.projects.active.is_none() || self.projects.overview || self.open_tabs.is_empty() {
            return;
        }
        if self.overlay.is_some() || self.view != super::MainView::Requests {
            return;
        }
        let id = self.active;
        self.send_request(id, cx);
    }

    pub(super) fn send_request(&mut self, id: u64, cx: &mut Context<Self>) {
        let Some(index) = self.index_of(id) else {
            return;
        };
        if self.requests[index].in_flight.is_some() {
            return;
        }

        let spec = match self.build_request_spec(id, cx) {
            Ok(spec) => spec,
            Err(message) => {
                self.requests[index].error = Some(message);
                cx.notify();
                return;
            }
        };
        self.requests[index].error = None;
        self.send_spec(id, spec, None, cx);
    }

    /// Sends one hop, capturing its route before history can evict the parent body.
    fn send_spec(&mut self, id: u64, spec: RequestSpec, from: Option<u64>, cx: &mut Context<Self>) {
        let Some(index) = self.index_of(id) else {
            return;
        };
        let prefix = from.and_then(|n| self.history.flow(n)).cloned();
        let backend = self.backend.clone();
        let upload_progress = spec
            .upload
            .as_ref()
            .filter(|upload| upload.has_files())
            .map(|_| acw::backend::UploadProgress::default());
        let observer = upload_progress.clone();
        let task = cx.spawn(async move |this, cx| {
            let run = if let Some(progress) = observer {
                backend.execute_with_upload_progress(spec, progress).await
            } else {
                backend.execute(spec).await
            };
            this.update(cx, |this, cx| {
                if this.draft(id).is_some() {
                    this.finish_run(id, run, prefix, from, cx)
                }
            })
            .ok();
        });
        self.requests[index].in_flight = Some(InFlight {
            upload_progress,
            started: Instant::now(),
            redirect_parent: from,
            _task: task,
        });
        cx.notify();
    }

    fn finish_run(
        &mut self,
        id: u64,
        run: RequestRun,
        prefix: Option<RedirectFlow>,
        from: Option<u64>,
        cx: &mut Context<Self>,
    ) {
        let redirect = inspect_redirect(&run);
        let number = self.history.push_with_flow(id, run, prefix);
        if let Some(from) = from {
            self.redirected_from.insert(number, from);
        }
        self.redirected_from.retain(|child, parent| {
            self.history.get(*child).is_some() && self.history.get(*parent).is_some()
        });
        for draft in &mut self.requests {
            if draft
                .shown_run
                .is_some_and(|n| self.history.get(n).is_none())
            {
                draft.shown_run = None;
                draft.shown_body = None;
            }
            if draft
                .pending_run
                .is_some_and(|n| self.history.get(n).is_none())
            {
                draft.pending_run = None;
                draft.presentation_task = None;
            }
        }

        let following = self.draft(id).is_some_and(|draft| draft.follow_redirects);
        match redirect {
            // Keep waiting: the chain's last response is the one to show.
            RedirectInspection::Ready(_)
                if following
                    && self
                        .history
                        .flow(number)
                        .is_some_and(|f| f.can_auto_follow()) =>
            {
                if let Redirect::Follow(hop) = classify(&self.history.get(number).unwrap().run) {
                    self.send_spec(id, hop.request, Some(number), cx);
                    return;
                }
            }
            RedirectInspection::Ready(_) if following => {
                self.history.mark_redirect_stop(number, FlowStop::Limit);
                self.show_toast(
                    format!("Automatic follow limit reached ({MAX_REDIRECTS} redirects)"),
                    cx,
                );
            }
            RedirectInspection::Blocked(error) if following => {
                self.show_toast(error.to_string(), cx)
            }
            _ => {}
        }

        if let Some(draft) = self.draft_mut(id) {
            draft.in_flight = None;
        }
        self.show_run(id, number, cx);
    }

    /// Sends the redirect the shown response asks for, as the next run of this request.
    pub(super) fn follow_redirect(&mut self, cx: &mut Context<Self>) {
        if let Some(number) = self.active_draft().shown_run {
            self.follow_redirect_number(number, cx);
        }
    }
    pub(super) fn follow_redirect_number(&mut self, number: u64, cx: &mut Context<Self>) {
        let id = self.active;
        if self.draft(id).is_none_or(|d| d.in_flight.is_some()) {
            return;
        }
        let Some(entry) = self.history.get(number).filter(|e| e.request_id == id) else {
            return;
        };
        if let Redirect::Follow(hop) = classify(&entry.run) {
            self.send_spec(id, hop.request, Some(number), cx);
        }
    }

    /// Drop the real network task, recording a canceled attempt without inventing a response.
    pub(super) fn stop_request(&mut self, id: u64) -> Option<u64> {
        let flight = self.draft_mut(id)?.in_flight.take()?;
        let parent = flight.redirect_parent;
        drop(flight);
        if let Some(number) = parent {
            self.history.mark_redirect_stop(number, FlowStop::Canceled);
        }
        parent
    }
    pub(super) fn cancel_active(&mut self, cx: &mut Context<Self>) {
        let id = self.active;
        let was_pending = self.draft(id).is_some_and(|d| d.in_flight.is_some());
        if let Some(draft) = self.draft_mut(id) {
            if draft.pending_run.take().is_some() {
                draft.presentation_task = None;
                draft.body_view = draft.shown_body_view;
                if !was_pending {
                    self.show_toast("Response preparation cancelled", cx);
                    cx.notify();
                    return;
                }
            }
        }
        if let Some(parent) = self.stop_request(id) {
            self.show_run(id, parent, cx);
        }
        if was_pending {
            self.show_toast("Request cancelled", cx);
        }
    }

    /// Steps to the previous (older) or next (newer) run of the active request.
    pub(super) fn step_run(&mut self, older: bool, cx: &mut Context<Self>) {
        let id = self.active;
        let Some(current) = self
            .draft(id)
            .and_then(|draft| draft.pending_run.or(draft.shown_run))
        else {
            return;
        };
        if let Some(number) = self
            .history
            .neighbor(current, older)
            .map(|entry| entry.number)
        {
            self.show_run(id, number, cx);
        }
    }

    pub(super) fn copy_curl(&mut self, cx: &mut Context<Self>) {
        match self
            .build_request_spec(self.active, cx)
            .and_then(|spec| try_to_curl(&spec))
        {
            Ok(command) => {
                cx.write_to_clipboard(ClipboardItem::new_string(command));
                self.show_toast("Copied cURL command", cx);
            }
            Err(message) => self.show_toast(message, cx),
        }
    }

    pub(super) fn copy_body(&mut self, cx: &mut Context<Self>) {
        if self.body_navigation.copying {
            return;
        }
        let draft = self.active_draft();
        let id = draft.id;
        let number = draft.shown_run;
        let mode = draft.shown_body_view;
        let body = draft.shown_body.clone();
        let entry = number.and_then(|n| self.history.share(n));
        if body.is_none() {
            self.show_toast("Nothing to copy", cx);
            return;
        }
        self.body_navigation.copying = true;
        self.show_toast("Preparing response text…", cx);
        cx.spawn(async move |this, cx| {
            let text = cx
                .background_spawn(async move {
                    if mode == super::request::BodyViewMode::Raw {
                        entry.and_then(|e| match &e.run.outcome {
                            acw::domain::RunOutcome::Completed(r) => {
                                std::str::from_utf8(&r.body).ok().map(str::to_owned)
                            }
                            _ => None,
                        })
                    } else {
                        body.and_then(|b| b.full_copy_text())
                    }
                })
                .await;
            this.update(cx, |this, cx| {
                let draft = this.active_draft();
                if draft.id != id || draft.shown_run != number || draft.shown_body_view != mode {
                    return;
                }
                this.body_navigation.copying = false;
                if let Some(text) = text {
                    cx.write_to_clipboard(ClipboardItem::new_string(text));
                    this.show_toast("Copied response text", cx);
                } else {
                    this.show_toast("Use Save original to keep binary bytes", cx);
                }
            })
            .ok();
        })
        .detach();
    }
}
