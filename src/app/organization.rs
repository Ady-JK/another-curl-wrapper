//! Request organization. Editing metadata never sends a request.
use super::{AcwApp, fields::FieldRole, overlay::Overlay};
use crate::ui::components::text_field::{TextField, TextFieldStyle};
use acw::domain::organization::{Folder, move_folder, new_id, validate_name};
use gpui::{Context, Entity, Window};

#[derive(Clone, PartialEq)]
pub(super) enum Target {
    Request(u64),
    Folder(String),
    Root,
}
#[derive(Clone)]
pub(super) enum OrganizationMode {
    Menu(Target),
    ProjectMenu(String),
    ConfirmRemoval(super::removal::RemovalTarget),
    ProjectName(Option<String>),
    Rename(Target),
    NewFolder(Option<String>),
    Move(Target),
}
pub(super) struct OrganizationEditor {
    pub mode: OrganizationMode,
    pub name: Entity<TextField>,
    pub error: Option<String>,
}
impl OrganizationEditor {
    pub fn new(cx: &mut Context<AcwApp>) -> Self {
        Self {
            mode: OrganizationMode::Menu(Target::Root),
            error: None,
            name: AcwApp::new_field(
                FieldRole::Organization,
                false,
                "Name",
                TextFieldStyle::body(),
                "",
                cx,
            ),
        }
    }
}
impl AcwApp {
    pub(super) fn target_label(&self, target: &Target, cx: &gpui::App) -> String {
        match target {
            Target::Root => "Collections".into(),
            Target::Request(id) => self.draft(*id).map(|d| d.label(cx)).unwrap_or_default(),
            Target::Folder(id) => self
                .folders
                .iter()
                .find(|f| &f.id == id)
                .map(|f| f.name.clone())
                .unwrap_or_default(),
        }
    }
    pub(super) fn organize(
        &mut self,
        mode: OrganizationMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_overlay(window, cx);
        let name = match &mode {
            OrganizationMode::Rename(target) => self.target_label(target, cx),
            OrganizationMode::ProjectName(Some(id)) => self
                .projects
                .catalog
                .projects
                .iter()
                .find(|p| &p.id == id)
                .map(|p| p.name.clone())
                .unwrap_or_default(),
            _ => String::new(),
        };
        let position = window.mouse_position();
        self.menu_anchor = (position.x.to_f64() as f32, position.y.to_f64() as f32);
        self.organization.mode = mode;
        self.organization.error = None;
        self.organization
            .name
            .update(cx, |field, cx| field.set_text(&name, cx));
        self.overlay = Some(Overlay::Organization);
        if matches!(
            self.organization.mode,
            OrganizationMode::Rename(_)
                | OrganizationMode::NewFolder(_)
                | OrganizationMode::ProjectName(_)
        ) {
            self.organization.name.read(cx).focus(window);
        } else {
            window.focus(&self.focus_handle);
        }
        cx.notify();
    }
    pub(super) fn apply_organization_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.organization.name.read(cx).text().trim().to_owned();
        if let Err(error) = validate_name(&name) {
            self.organization.error = Some(error);
            cx.notify();
            return;
        }
        match self.organization.mode.clone() {
            OrganizationMode::ProjectName(id) => {
                self.complete_project_name(id, name, window, cx);
                return;
            }
            OrganizationMode::Rename(Target::Request(id)) => {
                if self.draft(id).is_none() {
                    return;
                }
                self.remember_organization();
                self.draft_mut(id).unwrap().name = name;
            }
            OrganizationMode::Rename(Target::Folder(id)) => {
                self.remember_organization();
                if let Some(folder) = self.folders.iter_mut().find(|f| f.id == id) {
                    folder.name = name;
                }
            }
            OrganizationMode::NewFolder(parent) => {
                let mut folders = self.folders.clone();
                folders.push(Folder {
                    id: new_id(),
                    name,
                    parent,
                });
                if let Err(error) = acw::domain::organization::validate_folders(&folders) {
                    self.organization.error = Some(error);
                    cx.notify();
                    return;
                }
                self.remember_organization();
                self.projects.collection = folders.last().map(|f| f.id.clone());
                self.folders = folders;
            }
            _ => return,
        }
        self.close_overlay(window, cx);
        self.organization_changed("Saved · Undo available", cx);
    }
    pub(super) fn can_move(&self, target: &Target, parent: Option<&str>) -> bool {
        if parent.is_some_and(|id| !self.folders.iter().any(|f| f.id == id)) {
            return false;
        }
        match target {
            Target::Request(id) => {
                parent.is_some()
                    && self
                        .draft(*id)
                        .is_some_and(|d| d.folder.as_deref() != parent)
            }
            Target::Folder(id) => {
                let mut folders = self.folders.clone();
                self.folders.iter().any(|f| {
                    &f.id == id
                        && f.parent.is_none() == parent.is_none()
                        && f.parent.as_deref() != parent
                }) && move_folder(&mut folders, id, parent).is_ok()
            }
            Target::Root => false,
        }
    }
    pub(super) fn move_target(
        &mut self,
        target: Target,
        parent: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.can_move(&target, parent.as_deref()) {
            return;
        }
        self.remember_organization();
        match target {
            Target::Request(id) => self.draft_mut(id).unwrap().folder = parent.clone(),
            Target::Folder(id) => {
                let _ = move_folder(&mut self.folders, &id, parent.as_deref());
            }
            Target::Root => return,
        }
        if let Some(id) = parent {
            self.collapsed_folders.remove(&id);
        }
        self.close_overlay(window, cx);
        self.organization_changed("Moved · Undo available", cx);
    }
    pub(super) fn organization_changed(&mut self, message: &'static str, cx: &mut Context<Self>) {
        self.mark_dirty(cx);
        self.show_toast(message, cx);
        cx.notify();
    }
    pub(super) fn toggle_folder(&mut self, id: &str, cx: &mut Context<Self>) {
        if !self.collapsed_folders.remove(id) {
            self.collapsed_folders.insert(id.into());
        }
        cx.notify();
    }
}
