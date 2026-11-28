//! Bounded in-memory undo keeps deleted drafts (and their secrets) out of serialized snapshots.
use super::{AcwApp, organization::Target, request::RequestDraft};
use acw::domain::{Method, organization::Folder};
use gpui::{Context, Window};

pub(super) struct OrganizationUndo {
    metadata: Vec<(u64, String, Option<String>)>,
    folders: Vec<Folder>,
    shared_auth: acw::domain::ScopedAuth,
    removed: Vec<(usize, RequestDraft)>,
    pub added: Vec<u64>,
    pub imported_environments: Vec<String>,
    tabs: Vec<u64>,
    active: u64,
}
impl AcwApp {
    pub(super) fn remember_organization(&mut self) {
        if self.organization_undo.len() == 20 {
            self.organization_undo.remove(0);
        }
        self.organization_undo.push(OrganizationUndo {
            metadata: self
                .requests
                .iter()
                .map(|d| (d.id, d.name.clone(), d.folder.clone()))
                .collect(),
            folders: self.folders.clone(),
            shared_auth: self.shared_auth.clone(),
            removed: Vec::new(),
            added: Vec::new(),
            imported_environments: Vec::new(),
            tabs: self.open_tabs.clone(),
            active: self.active,
        });
    }
    pub(super) fn undo_organization(&mut self, cx: &mut Context<Self>) {
        let Some(undo) = self.organization_undo.pop() else {
            return;
        };
        self.requests.retain(|d| !undo.added.contains(&d.id));
        if !undo.imported_environments.is_empty() {
            let selected = self
                .active_environment
                .and_then(|i| self.environments.get(i))
                .map(|e| e.name.clone());
            self.environments
                .retain(|e| !undo.imported_environments.contains(&e.name));
            self.active_environment =
                selected.and_then(|name| self.environments.iter().position(|e| e.name == name));
        }
        for (index, draft) in undo.removed {
            self.requests.insert(index.min(self.requests.len()), draft);
        }
        let order: std::collections::HashMap<_, _> = undo
            .metadata
            .iter()
            .enumerate()
            .map(|(i, (id, _, _))| (*id, i))
            .collect();
        self.requests
            .sort_by_key(|d| order.get(&d.id).copied().unwrap_or(usize::MAX));
        for (id, name, folder) in undo.metadata {
            if let Some(draft) = self.draft_mut(id) {
                draft.name = name;
                draft.folder = folder;
            }
        }
        // Requests created since this action remain available. Avoid dangling folder links.
        // Restore policies only for recovered collections. Later edits to settings
        // on surviving collections (or the project) must not be undone by a rename.
        for (id, auth) in undo.shared_auth.collections {
            if !self.folders.iter().any(|f| f.id == id) && undo.folders.iter().any(|f| f.id == id) {
                self.shared_auth.collections.insert(id, auth);
            }
        }
        self.folders = undo.folders;
        self.shared_auth
            .collections
            .retain(|id, _| self.folders.iter().any(|f| &f.id == id));
        for draft in &mut self.requests {
            if draft
                .folder
                .as_ref()
                .is_some_and(|id| !self.folders.iter().any(|f| &f.id == id))
            {
                draft.folder = None;
            }
        }
        let extra_tabs: Vec<_> = self
            .open_tabs
            .iter()
            .copied()
            .filter(|id| !undo.tabs.contains(id) && self.draft(*id).is_some())
            .collect();
        self.open_tabs = undo
            .tabs
            .into_iter()
            .filter(|id| self.draft(*id).is_some())
            .collect();
        self.open_tabs.extend(extra_tabs);
        self.active = undo.active;
        if self.draft(self.active).is_none() {
            self.active = self.requests[0].id;
        }

        if self
            .draft(self.active)
            .is_some_and(|d| d.body_editor.check.is_none())
        {
            self.body_changed(self.active, cx);
        }
        self.organization_changed("Undone", cx);
    }
    pub(super) fn remove_target(
        &mut self,
        target: Target,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if target == Target::Root {
            return;
        }
        let folders = if let Target::Folder(id) = &target {
            acw::domain::organization::subtree_ids(&self.folders, id)
        } else {
            Default::default()
        };
        self.remember_organization();
        let mut removed = Vec::new();
        let mut kept = Vec::new();
        for (index, mut draft) in self.requests.drain(..).enumerate() {
            let remove = target == Target::Request(draft.id)
                || draft.folder.as_ref().is_some_and(|id| folders.contains(id));
            if remove {
                draft.body_editor.cancel_pending();
                if let Some(parent) = draft.in_flight.take().and_then(|f| f.redirect_parent) {
                    self.history
                        .mark_redirect_stop(parent, acw::domain::FlowStop::Canceled);
                }
                draft.presentation_task = None;
                draft.pending_run = None;
                removed.push((index, draft));
            } else {
                kept.push(draft);
            }
        }
        self.requests = kept;
        self.folders.retain(|f| !folders.contains(&f.id));
        self.shared_auth
            .collections
            .retain(|id, _| !folders.contains(id));
        self.open_tabs
            .retain(|id| self.requests.iter().any(|d| d.id == *id));
        if self.requests.is_empty() {
            let id = self.add_request(Method::Get, "", &[], "", cx);
            self.projects.scratch = Some(id);
            self.organization_undo.last_mut().unwrap().added.push(id);
        }
        if self.draft(self.active).is_none() {
            self.active = self
                .open_tabs
                .first()
                .copied()
                .unwrap_or(self.requests[0].id);
        }

        self.organization_undo.last_mut().unwrap().removed = removed;
        self.close_overlay(window, cx);
        self.organization_changed("Removed · Undo available", cx);
    }
}
