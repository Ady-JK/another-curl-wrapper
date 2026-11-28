//! Opening, closing, and editing requests.

use acw::domain::{DEFAULT_TIMEOUT, KeyValueRow, Method, query_rows};
use gpui::{Context, Window};

use super::AcwApp;
use super::MainView;
use super::fields::FieldRole;
use super::request::{RequestDraft, RequestTab, ResponseTab, RowKind};
use crate::ui::components::text_field::TextFieldStyle;

impl AcwApp {
    pub(super) fn next_id(&mut self) -> u64 {
        self.id_counter += 1;
        self.id_counter
    }

    pub(super) fn index_of(&self, id: u64) -> Option<usize> {
        self.requests.iter().position(|draft| draft.id == id)
    }

    pub(super) fn draft(&self, id: u64) -> Option<&RequestDraft> {
        self.requests.iter().find(|draft| draft.id == id)
    }

    pub(super) fn draft_mut(&mut self, id: u64) -> Option<&mut RequestDraft> {
        self.requests.iter_mut().find(|draft| draft.id == id)
    }

    /// The request being edited. There is always at least one.
    pub(super) fn active_draft(&self) -> &RequestDraft {
        self.draft(self.active)
            .or_else(|| self.requests.first())
            .expect("the workspace always has a request")
    }

    pub(super) fn add_request(
        &mut self,
        method: Method,
        url: &str,
        headers: &[(&str, &str)],
        body: &str,
        cx: &mut Context<Self>,
    ) -> u64 {
        let id = self.next_id();
        let url_field = Self::new_field(
            FieldRole::Url(id),
            false,
            "Enter a request URL",
            TextFieldStyle::mono(),
            url,
            cx,
        );
        let body_field = Self::new_field(
            FieldRole::Body(id),
            true,
            "Request body",
            TextFieldStyle::mono(),
            body,
            cx,
        );
        let timeout_field = Self::new_field(
            FieldRole::Setting,
            false,
            "30",
            TextFieldStyle::mono(),
            &DEFAULT_TIMEOUT.as_secs().to_string(),
            cx,
        );
        let params = query_rows(url)
            .iter()
            .map(|row| self.new_row(id, RowKind::Param, row, cx))
            .collect();
        let response_limit = Self::new_field(
            FieldRole::Setting,
            false,
            "256",
            TextFieldStyle::mono(),
            "256",
            cx,
        );
        let headers = headers
            .iter()
            .map(|(key, value)| {
                self.new_row(id, RowKind::Header, &KeyValueRow::new(*key, *value), cx)
            })
            .collect();
        let auth = Self::new_auth_draft(cx);

        self.requests.push(RequestDraft {
            stable_id: acw::domain::organization::new_id(),
            name: String::new(),
            folder: None,
            id,
            method,
            url: url_field,
            params,
            headers,
            body: body_field,
            body_editor: Default::default(),
            auth,
            timeout: timeout_field,
            response_limit,
            request_tab: RequestTab::Params,
            response_tab: ResponseTab::Body,
            body_view: super::request::BodyViewMode::Pretty,
            shown_body_view: super::request::BodyViewMode::Pretty,
            shown_run: None,
            flow_anchor: None,
            shown_body: None,
            pending_run: None,
            presentation_task: None,
            in_flight: None,
            error: None,
            verify_tls: true,
            follow_redirects: false,
        });
        id
    }

    /// Shows `id` in the tab bar (if needed) and makes it the active request.
    pub(super) fn open_request(&mut self, id: u64, cx: &mut Context<Self>) {
        if self.index_of(id).is_none() {
            return;
        }
        let mut folder = self.draft(id).and_then(|d| d.folder.clone());
        while let Some(id) = folder {
            self.collapsed_folders.remove(&id);
            folder = self
                .folders
                .iter()
                .find(|f| f.id == id)
                .and_then(|f| f.parent.clone());
        }
        if !self.open_tabs.contains(&id) {
            self.open_tabs.push(id);
            self.tab_entry_generation += 1;
            self.tab_entry = Some((id, self.tab_entry_generation));
        }
        self.closed_tabs.retain(|closed| *closed != id);
        self.active = id;
        if self
            .draft(id)
            .is_some_and(|d| d.body_editor.check.is_none())
        {
            self.body_changed(id, cx);
        }
        self.projects.overview = false;
        self.view = MainView::Requests;
        self.method_menu_open = false;
        self.mark_dirty(cx);
        cx.notify();
    }

    /// Closes a tab. The request stays in the sidebar; its pending request is cancelled.
    pub(super) fn close_tab(&mut self, id: u64, cx: &mut Context<Self>) {
        let Some(position) = self.open_tabs.iter().position(|open| *open == id) else {
            return;
        };
        self.open_tabs.remove(position);
        acw::domain::tab_tools::remember_closed(&mut self.closed_tabs, id);
        self.stop_request(id);
        if let Some(draft) = self.draft_mut(id) {
            draft.presentation_task = None;
            draft.pending_run = None;
        }
        if self.active == id && !self.open_tabs.is_empty() {
            let neighbor = position.saturating_sub(1).min(self.open_tabs.len() - 1);
            self.active = self.open_tabs[neighbor];
        }
        self.method_menu_open = false;
        self.mark_dirty(cx);
        cx.notify();
    }

    pub(super) fn new_request(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.new_request_in_folder(self.projects.collection.clone(), window, cx);
    }
    pub(super) fn new_request_in_folder(
        &mut self,
        folder: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.projects.active.is_none() {
            self.show_toast("Open a project first.", cx);
            return;
        }
        let folder = folder
            .or_else(|| self.projects.collection.clone())
            .or_else(|| self.folders.first().map(|f| f.id.clone()));
        if folder
            .as_ref()
            .is_some_and(|id| !self.folders.iter().any(|f| &f.id == id))
        {
            return;
        }
        self.remember_organization();
        let folder = folder.or_else(|| {
            let id = acw::domain::organization::new_id();
            self.folders.push(acw::domain::organization::Folder {
                id: id.clone(),
                name: "Collection".into(),
                parent: None,
            });
            self.projects.collection = Some(id.clone());
            Some(id)
        });
        let id = self.add_request(Method::Get, "", &[], "", cx);
        self.draft_mut(id).unwrap().folder = folder;
        self.draft_mut(id).unwrap().name = "Untitled request".into();
        self.draft_mut(id).unwrap().auth.inherit = true;
        self.organization_undo.last_mut().unwrap().added.push(id);
        self.close_overlay(window, cx);
        self.open_request(id, cx);
        self.focus_url(window, cx);
    }

    pub(super) fn focus_url(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.projects.active.is_none() || self.open_tabs.is_empty() || self.projects.overview {
            return;
        }
        self.view = MainView::Requests;
        self.view_preferences.request_collapsed = false;
        cx.notify();
        self.active_draft().url.read(cx).focus(window);
    }

    pub(super) fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.view_preferences.sidebar_collapsed = false;
        if self.projects.active.is_none() {
            self.project_search.read(cx).focus(window);
        } else {
            self.search.read(cx).focus(window);
        }
        cx.notify();
    }

    pub(super) fn set_method(&mut self, id: u64, method: Method, cx: &mut Context<Self>) {
        if let Some(draft) = self.draft_mut(id) {
            draft.method = method;
            // Without a body there is nothing to show on the Body tab.
            if !method.allows_body() && draft.request_tab == RequestTab::Body {
                draft.request_tab = RequestTab::Params;
            }
        }
        self.method_menu_open = false;
        self.mark_dirty(cx);
        cx.notify();
    }

    pub(super) fn set_request_tab(&mut self, id: u64, tab: RequestTab, cx: &mut Context<Self>) {
        if let Some(draft) = self.draft_mut(id) {
            draft.request_tab = tab;
        }
        cx.notify();
    }

    pub(super) fn set_response_tab(&mut self, id: u64, tab: ResponseTab, cx: &mut Context<Self>) {
        if let Some(draft) = self.draft_mut(id) {
            draft.response_tab = tab;
        }
        cx.notify();
    }

    /// Requests that match the sidebar search, in sidebar order.
    pub(super) fn matching_requests(&self, cx: &gpui::App) -> Vec<u64> {
        let query = self.search.read(cx).text().trim().to_lowercase();
        self.requests
            .iter()
            .filter(|draft| {
                Some(draft.id) != self.projects.scratch
                    && (query.is_empty()
                        || format!(
                            "{} {} {} {}",
                            draft.method,
                            draft.label(cx),
                            draft.url.read(cx).text(),
                            acw::domain::organization::folder_path(
                                &self.folders,
                                draft.folder.as_deref()
                            )
                        )
                        .to_lowercase()
                        .contains(&query))
            })
            .map(|draft| draft.id)
            .collect()
    }

    pub(super) fn toggle_row(
        &mut self,
        request_id: u64,
        kind: RowKind,
        row_id: u64,
        cx: &mut Context<Self>,
    ) {
        if let Some(row) = self
            .draft_mut(request_id)
            .and_then(|draft| draft.rows_mut(kind).iter_mut().find(|row| row.id == row_id))
        {
            row.enabled = !row.enabled;
        }
        if kind == RowKind::Param {
            self.sync_url_from_params(request_id, cx);
        }
        self.mark_dirty(cx);
        cx.notify();
    }

    pub(super) fn remove_row(
        &mut self,
        request_id: u64,
        kind: RowKind,
        row_id: u64,
        cx: &mut Context<Self>,
    ) {
        if let Some(draft) = self.draft_mut(request_id) {
            draft.rows_mut(kind).retain(|row| row.id != row_id);
        }
        if kind == RowKind::Param {
            self.sync_url_from_params(request_id, cx);
        }
        self.mark_dirty(cx);
        cx.notify();
    }

    /// Appends an empty row and puts the cursor in its key field.
    pub(super) fn add_row(
        &mut self,
        request_id: u64,
        kind: RowKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let row = self.new_row(request_id, kind, &KeyValueRow::new("", ""), cx);
        row.key.read(cx).focus(window);
        if let Some(draft) = self.draft_mut(request_id) {
            draft.rows_mut(kind).push(row);
        }
        self.lists.reveal(
            if kind == RowKind::Header {
                "request-headers"
            } else {
                "request-params"
            },
            self.draft(request_id)
                .map_or(0, |d| d.rows(kind).len().saturating_sub(1)),
        );
        cx.notify();
    }
}
