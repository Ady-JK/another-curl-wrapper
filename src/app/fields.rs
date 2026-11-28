//! Creating text fields and reacting to what the user types in them.

use acw::domain::{KeyValueRow, apply_query_rows, merge_url_query};
use gpui::{AppContext, Context, Entity};

use super::AcwApp;
use super::request::{RowKind, RowState};
use crate::ui::components::text_field::{TextField, TextFieldEvent, TextFieldStyle};

/// Which field an event came from.
#[derive(Debug, Clone, Copy)]
pub(super) enum FieldRole {
    Url(u64),
    Body(u64),
    BodyForm(u64, u64, bool),
    Param(u64),
    Header,
    /// Settings and Auth fields: nothing to sync, but the change is saved.
    Setting,
    ScopeAuth,
    Search,
    /// The command palette's query box.
    Palette,
    /// The proxy box in Settings.
    Proxy,
    /// The find box above the response body.
    Find,
    CurlImport,
    Environment,
    Organization,
    FontSearch,
    InterfaceSize,
    EditorSize,
}

impl AcwApp {
    pub(super) fn new_field(
        role: FieldRole,
        multiline: bool,
        placeholder: &'static str,
        style: TextFieldStyle,
        text: &str,
        cx: &mut Context<Self>,
    ) -> Entity<TextField> {
        let field = cx.new(|cx| TextField::new(multiline, placeholder, style, cx));
        field.update(cx, |field, cx| field.set_text(text, cx));
        cx.subscribe(&field, move |this, _field, event: &TextFieldEvent, cx| {
            this.on_field_event(role, *event, cx);
        })
        .detach();
        field
    }

    pub(super) fn new_row(
        &mut self,
        request_id: u64,
        kind: RowKind,
        row: &KeyValueRow,
        cx: &mut Context<Self>,
    ) -> RowState {
        let role = match kind {
            RowKind::Param => FieldRole::Param(request_id),
            RowKind::Header => FieldRole::Header,
        };
        let key = Self::new_field(role, false, "Key", TextFieldStyle::mono(), &row.key, cx);
        let value = Self::new_field(role, false, "Value", TextFieldStyle::mono(), &row.value, cx);
        RowState {
            focus: cx.focus_handle(),
            id: self.next_id(),
            enabled: row.enabled,
            key,
            value,
        }
    }

    fn on_field_event(&mut self, role: FieldRole, event: TextFieldEvent, cx: &mut Context<Self>) {
        if matches!((role, event), (FieldRole::Body(_), TextFieldEvent::Changed)) {
            self.body_format.undo = None;
        }
        // Anything typed except in the search box is part of the saved workspace.
        if matches!(event, TextFieldEvent::Changed)
            && matches!(
                role,
                FieldRole::Url(_)
                    | FieldRole::Body(_)
                    | FieldRole::Param(_)
                    | FieldRole::Header
                    | FieldRole::Setting
            )
        {
            self.mark_dirty(cx);
        }
        match (role, event) {
            (FieldRole::Body(id), TextFieldEvent::Changed) => self.body_changed(id, cx),
            (FieldRole::Body(_), TextFieldEvent::CursorMoved) => cx.notify(),
            (FieldRole::BodyForm(id, row, multipart), TextFieldEvent::Changed) => {
                self.body_form_changed(id, row, multipart, cx)
            }
            (FieldRole::ScopeAuth, TextFieldEvent::Changed) => cx.notify(),
            (FieldRole::ScopeAuth, TextFieldEvent::Submit) => {
                self.with_window(cx, |this, w, cx| this.save_scope_settings(w, cx))
            }
            (FieldRole::FontSearch, TextFieldEvent::Changed) => cx.notify(),
            (FieldRole::FontSearch, TextFieldEvent::Submit) => {
                self.with_window(cx, |this, w, cx| {
                    if let Some(font) = this.filtered_fonts(cx).first().cloned() {
                        this.choose_font(Some(font), w, cx);
                    }
                })
            }
            (FieldRole::InterfaceSize, TextFieldEvent::Submit | TextFieldEvent::Blurred) => {
                self.commit_font_size(super::appearance::FontTarget::Interface, cx)
            }
            (FieldRole::EditorSize, TextFieldEvent::Submit | TextFieldEvent::Blurred) => {
                self.commit_font_size(super::appearance::FontTarget::Editor, cx)
            }
            (FieldRole::Organization, TextFieldEvent::Changed) => {
                self.organization.error = None;
                cx.notify();
            }
            (FieldRole::Organization, TextFieldEvent::Submit) => self
                .with_window(cx, |this, window, cx| {
                    this.apply_organization_name(window, cx)
                }),
            (FieldRole::CurlImport, TextFieldEvent::Changed) => self.preview_curl_import(cx),
            (FieldRole::Environment, TextFieldEvent::Changed) => self.environment_changed(cx),
            (FieldRole::Url(id), TextFieldEvent::Changed) => {
                if let Some(draft) = self.draft_mut(id) {
                    draft.error = None;
                }
                self.sync_params_from_url(id, cx);
                cx.notify();
            }
            (FieldRole::Url(id), TextFieldEvent::Submit) => self.send_request(id, cx),
            (FieldRole::Param(id), TextFieldEvent::Changed) => self.sync_url_from_params(id, cx),
            (
                FieldRole::Header | FieldRole::Setting | FieldRole::Search,
                TextFieldEvent::Changed,
            ) => cx.notify(),
            (FieldRole::Find, TextFieldEvent::Changed) => self.find_restart(cx),
            (FieldRole::Find, TextFieldEvent::Submit | TextFieldEvent::Next) => {
                self.step_find(true, cx)
            }
            (FieldRole::Find, TextFieldEvent::Previous) => self.step_find(false, cx),
            (FieldRole::Palette, TextFieldEvent::Changed) => {
                self.palette_selected = 0;
                cx.notify();
            }
            (FieldRole::Palette, TextFieldEvent::Next) => self.move_palette_selection(true, cx),
            (FieldRole::Palette, TextFieldEvent::Previous) => {
                self.move_palette_selection(false, cx)
            }
            (FieldRole::Palette, TextFieldEvent::Submit) => self.run_selected_command(cx),
            (FieldRole::Proxy, TextFieldEvent::Submit) => {
                self.with_window(cx, |this, window, cx| this.apply_proxy(window, cx));
            }
            _ => {}
        }
    }

    /// After the URL text changed, refresh the params table from its query.
    fn sync_params_from_url(&mut self, request_id: u64, cx: &mut Context<Self>) {
        let Some(index) = self.index_of(request_id) else {
            return;
        };
        let url = self.requests[index].url.read(cx).text().to_owned();
        let current = self.requests[index].key_values(RowKind::Param, cx);

        let mut merged = current.clone();
        merge_url_query(&mut merged, &url);
        if merged == current {
            return;
        }

        let rows: Vec<RowState> = merged
            .iter()
            .map(|row| self.new_row(request_id, RowKind::Param, row, cx))
            .collect();
        self.requests[index].params = rows;
    }

    /// After a param row changed, rewrite the URL's query to match the table.
    pub(super) fn sync_url_from_params(&mut self, request_id: u64, cx: &mut Context<Self>) {
        let Some(index) = self.index_of(request_id) else {
            return;
        };
        let draft = &self.requests[index];
        let rows = draft.key_values(RowKind::Param, cx);
        let url = draft.url.read(cx).text().to_owned();

        let updated = apply_query_rows(&url, &rows);
        if updated != url {
            draft
                .url
                .update(cx, |field, cx| field.set_text(&updated, cx));
        }
        cx.notify();
    }
}
