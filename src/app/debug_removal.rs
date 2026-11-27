//! Recoverable deletion controller fixtures, always using caller-provided temporary data.
use super::{
    AcwApp,
    organization::{OrganizationMode as Mode, Target},
    removal::RemovalTarget,
};
use gpui::Context;
impl AcwApp {
    pub(super) fn debug_removal_step(&mut self, name: &str, cx: &mut Context<Self>) -> bool {
        match name {
            "removalcheck" => self.with_window(cx, |this, w, cx| {
                let id = this
                    .requests
                    .iter()
                    .find(|d| Some(d.id) != this.projects.scratch)
                    .unwrap()
                    .id;
                let count = this.requests.len();
                let folders = this.folders.len();
                let tabs = this.open_tabs.clone();
                this.organize(
                    Mode::ConfirmRemoval(RemovalTarget::Item(Target::Request(id))),
                    w,
                    cx,
                );
                this.close_overlay(w, cx);
                assert_eq!(this.requests.len(), count);
                assert_eq!(this.open_tabs, tabs);
                this.organize(
                    Mode::ConfirmRemoval(RemovalTarget::Item(Target::Request(id))),
                    w,
                    cx,
                );
                this.confirm_removal(w, cx);
                assert!(this.draft(id).is_none());
                this.undo_organization(cx);
                assert!(this.draft(id).is_some());
                assert_eq!(this.requests.len(), count);
                let folder = this.folders[0].id.clone();
                this.organize(
                    Mode::ConfirmRemoval(RemovalTarget::Item(Target::Folder(folder.clone()))),
                    w,
                    cx,
                );
                this.close_overlay(w, cx);
                assert_eq!(this.folders.len(), folders);
                this.organize(
                    Mode::ConfirmRemoval(RemovalTarget::Item(Target::Folder(folder.clone()))),
                    w,
                    cx,
                );
                this.confirm_removal(w, cx);
                assert!(!this.folders.iter().any(|f| f.id == folder));
                this.undo_organization(cx);
                assert_eq!(this.folders.len(), folders);
                assert_eq!(this.requests.len(), count);
                eprintln!("ACW_DELETE_CANCEL_CONFIRM_UNDO_OK");
            }),
            "trashinactive" => self.with_window(cx, |this, w, cx| {
                let active = this.projects.active.clone().unwrap();
                let other = this
                    .projects
                    .catalog
                    .projects
                    .iter()
                    .find(|p| p.id != active)
                    .unwrap()
                    .id
                    .clone();
                let count = this.requests.len();
                let tabs = this.open_tabs.clone();
                this.organize(
                    Mode::ConfirmRemoval(RemovalTarget::Project(other.clone())),
                    w,
                    cx,
                );
                this.confirm_removal(w, cx);
                assert_eq!(this.projects.active.as_ref(), Some(&active));
                assert_eq!(this.requests.len(), count);
                assert_eq!(this.open_tabs, tabs);
                this.restore_trashed_project(&other, cx);
                assert_eq!(this.projects.active.as_ref(), Some(&active));
                assert!(this.projects.catalog.trashed_projects.is_empty());
                eprintln!("ACW_INACTIVE_PROJECT_TRASH_ISOLATION_OK");
            }),
            "trashactive" => self.with_window(cx, |this, w, cx| {
                let id = this.projects.active.clone().unwrap();
                let count = this
                    .requests
                    .iter()
                    .filter(|d| Some(d.id) != this.projects.scratch)
                    .count();
                this.organize(
                    Mode::ConfirmRemoval(RemovalTarget::Project(id.clone())),
                    w,
                    cx,
                );
                this.close_overlay(w, cx);
                assert_eq!(this.projects.active.as_ref(), Some(&id));
                this.organize(
                    Mode::ConfirmRemoval(RemovalTarget::Project(id.clone())),
                    w,
                    cx,
                );
                this.confirm_removal(w, cx);
                assert!(this.projects.active.is_none());
                assert!(this.open_tabs.is_empty());
                assert!(this.projects.catalog.projects.iter().all(|p| p.id != id));
                assert_eq!(
                    this.projects
                        .catalog
                        .trashed_projects
                        .iter()
                        .find(|p| p.id == id)
                        .unwrap()
                        .requests,
                    count
                );
                this.select_project(id, cx);
                assert!(this.projects.active.is_none() && !this.projects.loading);
                eprintln!("ACW_ACTIVE_PROJECT_TRASH_AND_OPEN_GUARD_OK");
            }),
            "restoretrash" => {
                let id = self.projects.catalog.trashed_projects[0].id.clone();
                self.restore_trashed_project(&id, cx);
                assert!(self.projects.catalog.trashed_projects.is_empty());
                eprintln!("ACW_PROJECT_RESTORE_OK");
            }
            "trashpending" => self.with_window(cx, |this, w, cx| {
                let id = this.projects.catalog.projects[0].id.clone();
                this.select_project(id.clone(), cx);
                assert!(this.projects.loading);
                this.organize(Mode::ConfirmRemoval(RemovalTarget::Project(id)), w, cx);
                this.confirm_removal(w, cx);
            }),
            "trashpendingassert" => {
                assert!(self.projects.active.is_none() && !self.projects.loading);
                assert!(self.projects.catalog.projects.is_empty());
                assert_eq!(self.projects.catalog.trashed_projects.len(), 1);
                eprintln!("ACW_TRASH_DISCARDS_PENDING_PROJECT_LOAD_OK");
            }
            _ => return false,
        }
        true
    }
}
