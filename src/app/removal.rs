//! Confirmation and recoverable project removal; no workspace files are deleted.
use super::{
    AcwApp,
    organization::{OrganizationMode, Target},
};
use gpui::{Context, Window};
#[derive(Clone)]
pub(super) enum RemovalTarget {
    Project(String),
    Item(Target),
}
impl AcwApp {
    pub(super) fn show_project_trash(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_overlay(window, cx);
        self.leave_project(cx);
        self.projects.show_trash = true;
        self.project_search.update(cx, |f, cx| f.set_text("", cx));
        cx.notify();
    }
    pub(super) fn restore_trashed_project(&mut self, id: &str, cx: &mut Context<Self>) {
        match self.projects.catalog.restore_project(id) {
            Ok(()) => {
                self.mark_dirty(cx);
                self.show_toast("Project restored", cx);
            }
            Err(error) => self.show_toast(error, cx),
        }
    }
    pub(super) fn confirm_removal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let OrganizationMode::ConfirmRemoval(target) = self.organization.mode.clone() else {
            return;
        };
        match target {
            RemovalTarget::Project(id) => {
                if !self.projects.catalog.projects.iter().any(|p| p.id == id) {
                    self.close_overlay(window, cx);
                    return;
                }
                if self.projects.active.as_ref() == Some(&id) {
                    self.leave_project(cx);
                }
                // A background load must never revive an item after it was removed.
                self.projects.load_generation += 1;
                self.projects.loading = false;
                if let Err(error) = self.projects.catalog.trash(&id) {
                    self.show_toast(error, cx);
                    return;
                }
                self.close_overlay(window, cx);
                self.projects.show_trash = false;
                self.mark_dirty(cx);
                self.show_toast("Project moved to Trash · Restore it from Projects", cx);
            }
            RemovalTarget::Item(target) => self.remove_target(target, window, cx),
        }
    }
}
