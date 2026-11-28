//! Project switching keeps live drafts and secrets in memory, with separate redacted stores.
pub(super) use super::project_state::Projects;
use super::{AcwApp, MainView, project_state::ProjectSession};
use acw::{
    domain::{RunHistory, organization::Folder},
    persist::{Loaded, SavedWorkspace, Store},
};
use gpui::{App, AppContext, Context, Window};
use std::sync::Arc;
impl AcwApp {
    pub(super) fn initialize_projects(&mut self, loaded: Option<Loaded>, cx: &mut Context<Self>) {
        if let Some(Loaded::Unreadable { reason, backup }) = &loaded {
            self.show_toast(
                format!(
                    "Could not migrate the previous workspace: {reason}. {}",
                    if backup.is_some() {
                        "The original file was kept as a backup."
                    } else {
                        "The original file was left untouched."
                    }
                ),
                cx,
            );
        }
        let loaded = match loaded {
            Some(Loaded::Workspace(saved)) if !cfg!(feature = "dev-lab") => {
                acw::persist::remove_legacy_examples(saved)
                    .0
                    .map(Loaded::Workspace)
            }
            other => other,
        };
        if self.projects.catalog.is_pristine() {
            if let Some(Loaded::Workspace(mut saved)) = loaded {
                acw::projects::normalize_collections(&mut saved);
                let id = self
                    .projects
                    .catalog
                    .create("Imported workspace", acw::projects::now())
                    .unwrap();
                self.projects.active = Some(id.clone());
                self.store = self.project_store(&id);
                self.apply_app_preferences(acw::projects::Preferences {
                    appearance: Default::default(),
                    view: saved.view_preferences.clone(),
                    request_height: saved.request_height,
                    show_compare: saved.show_compare,
                    vim: saved.vim,
                });
                self.restore(saved, cx);
                self.ensure_scratch(cx);
                self.leave_project(cx);
            } else {
                #[cfg(feature = "dev-lab")]
                {
                    let id = self
                        .projects
                        .catalog
                        .create("Local examples", acw::projects::now())
                        .unwrap();
                    self.projects.active = Some(id.clone());
                    self.store = self.project_store(&id);
                    self.seed_examples(cx);
                    let mut saved = self.snapshot(cx);
                    acw::projects::normalize_collections(&mut saved);
                    self.requests.clear();
                    self.restore(saved, cx);
                    self.leave_project(cx);
                }
            }
        }
        self.store = None;
        self.ensure_scratch(cx);
    }
    fn project_store(&self, id: &str) -> Option<Arc<Store>> {
        self.projects
            .store
            .as_ref()
            .and_then(|s| s.workspace(id).ok())
            .map(Arc::new)
    }
    pub(super) fn ensure_scratch(&mut self, cx: &mut Context<Self>) {
        if self.requests.is_empty() {
            let id = self.add_request(acw::domain::Method::Get, "", &[], "", cx);
            self.projects.scratch = Some(id);
            self.active = id;
        }
    }
    pub(super) fn project_name(&self) -> &str {
        self.projects
            .active
            .as_ref()
            .and_then(|id| self.projects.catalog.projects.iter().find(|p| &p.id == id))
            .map_or("Projects", |p| p.name.as_str())
    }
    pub(super) fn apply_app_preferences(&mut self, p: acw::projects::Preferences) {
        self.appearance = p.appearance;
        self.view_preferences = p.view;
        self.request_height = gpui::px(p.request_height);
        self.show_compare = p.show_compare;
        self.vim = p.vim;
    }
    pub(super) fn update_project_counts(&mut self) {
        self.projects.catalog.preferences = acw::projects::Preferences {
            appearance: self.appearance.clone(),
            view: self.view_preferences.clone(),
            request_height: self.request_height.to_f64() as f32,
            show_compare: self.show_compare,
            vim: self.vim,
        };
        if self.projects.active.is_some()
            && self
                .requests
                .iter()
                .any(|d| Some(d.id) != self.projects.scratch && d.folder.is_none())
        {
            let folder = self
                .projects
                .collection
                .clone()
                .filter(|id| self.folders.iter().any(|f| &f.id == id))
                .or_else(|| self.folders.first().map(|f| f.id.clone()))
                .unwrap_or_else(|| {
                    let id = acw::domain::organization::new_id();
                    self.folders.push(Folder {
                        id: id.clone(),
                        name: "Collection".into(),
                        parent: None,
                    });
                    id
                });
            for d in &mut self.requests {
                if Some(d.id) != self.projects.scratch && d.folder.is_none() {
                    d.folder = Some(folder.clone());
                }
            }
            if self.projects.collection.is_none() {
                self.projects.collection = Some(folder);
            }
        }
        if self
            .projects
            .collection
            .as_ref()
            .is_some_and(|id| !self.folders.iter().any(|f| &f.id == id))
        {
            self.projects.collection = self.folders.first().map(|f| f.id.clone());
        }
        if let Some(id) = &self.projects.active {
            if let Some(p) = self
                .projects
                .catalog
                .projects
                .iter_mut()
                .find(|p| &p.id == id)
            {
                p.requests = self
                    .requests
                    .iter()
                    .filter(|d| Some(d.id) != self.projects.scratch)
                    .count();
                p.collections = self.folders.iter().filter(|f| f.parent.is_none()).count();
            }
        }
    }
    pub(super) fn leave_project(&mut self, cx: &mut Context<Self>) {
        self.projects.load_generation += 1;
        self.projects.loading = false;
        if let Some(id) = self.projects.active.take() {
            self.projects.active = Some(id.clone());
            self.update_project_counts();
            let snapshot = self.snapshot(cx);
            self.projects.active = None;
            for d in &mut self.requests {
                d.body_editor.cancel_pending();
                if let Some(parent) = d.in_flight.take().and_then(|f| f.redirect_parent) {
                    self.history
                        .mark_redirect_stop(parent, acw::domain::FlowStop::Canceled);
                }
                d.presentation_task = None;
                d.pending_run = None;
            }
            self.save_revision += 1;
            let session = ProjectSession {
                requests: std::mem::take(&mut self.requests),
                folders: std::mem::take(&mut self.folders),
                shared_auth: std::mem::take(&mut self.shared_auth),
                tabs: std::mem::take(&mut self.open_tabs),
                closed_tabs: std::mem::take(&mut self.closed_tabs),
                active: self.active,
                scratch: self.projects.scratch.take(),
                history: std::mem::replace(&mut self.history, RunHistory::new()),
                redirects: std::mem::take(&mut self.redirected_from),
                environments: std::mem::take(&mut self.environments),
                environment: self.active_environment.take(),
                undo: std::mem::take(&mut self.organization_undo),
                collapsed: std::mem::take(&mut self.collapsed_folders),
                collection: self.projects.collection.take(),
                store: self.store.take(),
                snapshot: Arc::new(snapshot),
                revision: self.save_revision,
            };
            self.projects.sessions.insert(id, session);
        }
        self.shared_auth = Default::default();
        self.scope_editor = None;
        self.requests.clear();
        self.projects.scratch = None;
        self.open_tabs.clear();
        self.closed_tabs.clear();
        self.body_format.cancel();
        self.flow_view = Default::default();
        self.tab_entry = None;
        self.ensure_scratch(cx);
        self.view = MainView::Requests;
        self.clear_curl_import(cx);
        self.clear_environment_editor(cx);
        self.clear_collection_dialog();
        self.overlay = None;
        self.method_menu_open = false;
        self.find_open = false;
        self.body_search = Default::default();
        self.body_navigation = Default::default();
        self.body_cursor = 0;
        self.find_current = 0;
        self.find_field.update(cx, |f, cx| f.set_text("", cx));
        self.body_scroll = gpui::UniformListScrollHandle::new();
        self.search.update(cx, |f, cx| f.set_text("", cx));
        self.mark_dirty(cx);
        cx.notify();
    }
    pub(super) fn select_project(&mut self, id: String, cx: &mut Context<Self>) {
        if !self.projects.catalog.projects.iter().any(|p| p.id == id) {
            return;
        }
        self.leave_project(cx);
        self.projects.show_trash = false;
        if let Some(s) = self.projects.sessions.remove(&id) {
            self.requests = s.requests;
            self.folders = s.folders;
            self.shared_auth = s.shared_auth;
            self.open_tabs = s.tabs;
            self.closed_tabs = s.closed_tabs;
            self.active = s.active;
            self.projects.scratch = s.scratch;
            self.history = s.history;
            self.redirected_from = s.redirects;
            self.environments = s.environments;
            self.active_environment = s.environment;
            self.organization_undo = s.undo;
            self.collapsed_folders = s.collapsed;
            self.projects.collection = s.collection;
            self.store = s.store;
            self.activate_project(id, cx);
            return;
        }
        self.projects.loading = true;
        self.projects.load_generation += 1;
        let generation = self.projects.load_generation;
        let store = self.project_store(&id);
        let reader = store.clone();
        cx.spawn(async move |this, cx| {
            let loaded = cx
                .background_spawn(async move { reader.map(|s| s.load()) })
                .await;
            this.update(cx, |this, cx| {
                if this.projects.load_generation != generation
                    || !this.projects.catalog.projects.iter().any(|p| p.id == id)
                {
                    return;
                }
                this.projects.loading = false;
                if let Some(Loaded::Unreadable { .. }) = loaded {
                    this.show_toast(
                        "Could not open this project. Its workspace was preserved as a backup.",
                        cx,
                    );
                    return;
                }
                this.requests.clear();
                this.projects.scratch = None;
                this.store = store;
                if let Some(Loaded::Workspace(mut w)) = loaded {
                    acw::projects::normalize_collections(&mut w);
                    this.restore(w, cx);
                }
                this.ensure_scratch(cx);
                this.activate_project(id, cx);
            })
            .ok();
        })
        .detach();
        cx.notify();
    }
    fn activate_project(&mut self, id: String, cx: &mut Context<Self>) {
        self.projects.catalog.touch(&id, acw::projects::now());
        let open_settings = self.pending_project_settings.as_ref() == Some(&id);
        self.pending_project_settings = None;
        self.projects.active = Some(id.clone());
        self.body_changed(self.active, cx);
        if open_settings {
            self.with_window(cx, move |this, w, cx| {
                if this.projects.active.as_ref() == Some(&id) {
                    this.open_scope_settings(super::scoped_auth::ScopeTarget::Project, w, cx)
                }
            });
        }
        if self.projects.collection.is_none() {
            self.projects.collection = self.folders.first().map(|f| f.id.clone());
        }
        self.projects.overview = self.open_tabs.is_empty();
        self.view = MainView::Requests;
        self.mark_dirty(cx);
        cx.notify();
    }
    pub(super) fn complete_project_name(
        &mut self,
        id: Option<String>,
        name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let result = if let Some(id) = id {
            self.projects.catalog.rename(&id, &name).map(|_| None)
        } else {
            self.projects
                .catalog
                .create(&name, acw::projects::now())
                .map(Some)
        };
        match result {
            Ok(id) => {
                self.close_overlay(window, cx);
                self.mark_dirty(cx);
                if let Some(id) = id {
                    self.select_project(id, cx);
                }
            }
            Err(e) => {
                self.organization.error = Some(e);
                cx.notify();
            }
        }
    }
    pub(super) fn select_collection(&mut self, id: String, cx: &mut Context<Self>) {
        self.projects.collection = Some(id);
        self.view = MainView::Requests;
        self.projects.overview = true;
        self.mark_dirty(cx);
        cx.notify();
    }
    pub(super) fn save_jobs(&self, cx: &App) -> Vec<(Arc<Store>, Arc<SavedWorkspace>, u64)> {
        let mut jobs = Vec::new();
        for s in self.projects.sessions.values() {
            if let Some(store) = &s.store {
                jobs.push((store.clone(), s.snapshot.clone(), s.revision));
            }
        }
        if let Some(store) = &self.store {
            if self.projects.active.is_some() {
                jobs.push((
                    store.clone(),
                    Arc::new(self.snapshot(cx)),
                    self.save_revision,
                ));
            }
        }
        jobs
    }
}
