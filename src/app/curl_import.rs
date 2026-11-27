//! Paste and preview are transient. Only the explicitly imported draft is saved.
use std::time::Duration;

use acw::import::{ImportedRequest, from_curl};
use gpui::{AppContext, Context, Entity, Window};

use super::{AcwApp, MainView, fields::FieldRole, overlay::Overlay, request::RequestTab};
use crate::ui::components::text_field::{TextField, TextFieldStyle};

pub(super) struct CurlImportState {
    pub field: Entity<TextField>,
    pub preview: Option<Result<ImportedRequest, String>>,
    pub pending: bool,
    generation: u64,
}

impl CurlImportState {
    pub fn new(cx: &mut Context<AcwApp>) -> Self {
        Self {
            field: AcwApp::new_field(
                FieldRole::CurlImport,
                true,
                "Paste a cURL command",
                TextFieldStyle::mono(),
                "",
                cx,
            ),
            preview: None,
            pending: false,
            generation: 0,
        }
    }

    pub fn ready(&self) -> bool {
        !self.pending && matches!(self.preview, Some(Ok(_)))
    }
}

impl AcwApp {
    pub(super) fn open_curl_import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.projects.active.is_none() {
            self.show_toast("Open a project first.", cx);
            return;
        }
        self.close_overlay(window, cx);
        self.clear_curl_import(cx);
        self.overlay = Some(Overlay::CurlImport);
        self.method_menu_open = false;
        self.curl_import.field.read(cx).focus(window);
        cx.notify();
    }

    pub(super) fn clear_curl_import(&mut self, cx: &mut Context<Self>) {
        self.curl_import.generation += 1;
        self.curl_import.preview = None;
        self.curl_import.pending = false;
        self.curl_import
            .field
            .update(cx, |field, cx| field.set_text("", cx));
    }

    pub(super) fn preview_curl_import(&mut self, cx: &mut Context<Self>) {
        self.curl_import.generation += 1;
        let generation = self.curl_import.generation;
        self.curl_import.preview = None;
        self.curl_import.pending = !self.curl_import.field.read(cx).text().trim().is_empty();
        cx.notify();
        if !self.curl_import.pending {
            return;
        }
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(120))
                .await;
            let text = this
                .update(cx, |this, cx| {
                    (this.overlay == Some(Overlay::CurlImport)
                        && this.curl_import.generation == generation)
                        .then(|| this.curl_import.field.read(cx).text().to_owned())
                })
                .ok()
                .flatten();
            let Some(text) = text else {
                return;
            };
            let result = cx.background_spawn(async move { from_curl(&text) }).await;
            this.update(cx, |this, cx| {
                if this.overlay == Some(Overlay::CurlImport)
                    && this.curl_import.generation == generation
                {
                    this.curl_import.preview = Some(result);
                    this.curl_import.pending = false;
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    pub(super) fn apply_curl_import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.overlay != Some(Overlay::CurlImport) || !self.curl_import.ready() {
            return;
        }
        let Some(Ok(imported)) = self.curl_import.preview.take() else {
            return;
        };
        let spec = imported.request;
        let body = spec
            .body
            .as_deref()
            .and_then(|bytes| std::str::from_utf8(bytes).ok())
            .unwrap_or("");
        let headers: Vec<_> = spec
            .headers
            .iter()
            .map(|h| (h.name.as_str(), h.value.as_str()))
            .collect();
        let id = self.add_request(spec.method, spec.url.as_str(), &headers, body, cx);
        let timeout = spec.timeout.as_secs_f64().to_string();
        if let Some(draft) = self.draft_mut(id) {
            draft.verify_tls = spec.verify_tls;
            draft.follow_redirects = imported.follow_redirects;
            draft.request_tab = if spec.body.is_some() {
                RequestTab::Body
            } else {
                RequestTab::Headers
            };
            draft
                .timeout
                .update(cx, |field, cx| field.set_text(&timeout, cx));
            draft.response_limit.update(cx, |field, cx| {
                field.set_text(&(spec.response_body_limit / (1024 * 1024)).to_string(), cx)
            });
        }
        self.close_overlay(window, cx);
        self.view = MainView::Requests;
        self.open_request(id, cx);
        self.show_toast("Request imported. Review it before sending.", cx);
    }

    pub(super) fn curl_preview_summary(&self) -> String {
        match &self.curl_import.preview {
            Some(Ok(imported)) => {
                let spec = &imported.request;
                format!(
                    "{} headers · {} body bytes · TLS verification {} · redirects {}",
                    spec.headers.len(),
                    spec.body.as_ref().map_or(0, Vec::len),
                    if spec.verify_tls { "on" } else { "OFF" },
                    if imported.follow_redirects {
                        "followed"
                    } else {
                        "manual"
                    }
                )
            }
            Some(Err(error)) => error.clone(),
            None if self.curl_import.pending => "Preparing preview…".into(),
            None => "Paste a cURL command to preview the request.".into(),
        }
    }
}
