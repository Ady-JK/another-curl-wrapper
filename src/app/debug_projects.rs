//! Debug-only controller E2E. Run with an isolated ACW_DATA_DIR, never user data.
use super::{
    AcwApp,
    organization::{OrganizationMode as Mode, Target},
    project_drag::ProjectDrag,
};
use acw::domain::{
    AuthKind, Environment, Variable,
    organization::drag::{Destination, Item},
};
use gpui::Context;
impl AcwApp {
    pub(super) fn debug_project_step(
        &mut self,
        name: &str,
        arg: &str,
        cx: &mut Context<Self>,
    ) -> bool {
        match name {
            "pcancelstart" => {
                let url = url::Url::parse(arg).expect("fixture URL");
                assert!(url.host_str().is_some_and(|h| h == "127.0.0.1"));
                let id = self.add_request(acw::domain::Method::Get, arg, &[], "", cx);
                self.draft_mut(id).unwrap().name = "Pending".into();
                self.open_request(id, cx);
                self.send_active(cx);
                assert!(self.active_draft().in_flight.is_some());
            }
            "pcancelassert" => {
                assert_eq!(self.matching_requests(cx).len(), 1);
                assert!(self.history.is_empty());
                assert!(self.requests.iter().all(|d| d.in_flight.is_none()));
                eprintln!("ACW_PROJECT_SWITCH_CANCEL_OK");
            }
            "pmigrated" => {
                assert_eq!(self.matching_requests(cx).len(), 1);
                assert_eq!(self.active_draft().name, "Existing request");
                assert!(self.active_draft().folder.is_some());
                assert_eq!(self.project_name(), "Imported workspace");
                eprintln!("ACW_PROJECT_MIGRATION_OK");
            }
            "pcreate" => {
                let name = arg.to_owned();
                self.with_window(cx, move |this, w, cx| {
                    this.organize(Mode::ProjectName(None), w, cx);
                    this.organization
                        .name
                        .update(cx, |f, cx| f.set_text(&name, cx));
                    this.apply_organization_name(w, cx);
                });
            }
            "pselect" => {
                let index: usize = arg.parse().unwrap();
                let id = self.projects.catalog.projects[index].id.clone();
                self.select_project(id, cx);
            }
            "pleave" => self.leave_project(cx),
            "ppicker" => {
                assert!(self.projects.active.is_none());
                assert!(!self.projects.loading);
                assert!(self.open_tabs.is_empty());
                eprintln!("ACW_PROJECT_PICKER_OK");
            }
            "pempty" => {
                assert!(self.projects.active.is_some());
                assert_eq!(self.matching_requests(cx).len(), 0);
                assert!(self.open_tabs.is_empty());
                assert!(self.folders.is_empty());
                assert!(self.environments.is_empty());
                assert!(self.history.is_empty());
                eprintln!("ACW_PROJECT_ISOLATION_OK");
            }
            "pseed" => self.with_window(cx, |this, w, cx| {
                this.organize(Mode::NewFolder(None), w, cx);
                this.organization
                    .name
                    .update(cx, |f, cx| f.set_text("Accounts", cx));
                this.apply_organization_name(w, cx);
                let collection = this.folders.last().unwrap().id.clone();
                this.new_request_in_folder(Some(collection.clone()), w, cx);
                let first = this.active;
                this.organize(Mode::Rename(Target::Request(first)), w, cx);
                this.organization
                    .name
                    .update(cx, |f, cx| f.set_text("List users", cx));
                this.apply_organization_name(w, cx);
                this.active_draft()
                    .url
                    .clone()
                    .update(cx, |f, cx| f.set_text("http://127.0.0.1:8080/ok", cx));
                this.active_draft()
                    .auth
                    .token
                    .clone()
                    .update(cx, |f, cx| f.set_text("fixture-secret-never-persist", cx));
                this.set_auth_kind(first, AuthKind::Bearer, cx);
                this.environments = vec![Environment {
                    name: "Development".into(),
                    variables: vec![Variable {
                        name: "token".into(),
                        value: "fixture-environment-secret".into(),
                        secret: true,
                    }],
                }];
                this.duplicate_request(first, w, cx);
                let second = this.active;
                let stable = this.active_draft().stable_id.clone();
                let first_stable = this.draft(first).unwrap().stable_id.clone();
                let payload = ProjectDrag {
                    project: this.projects.active.clone().unwrap(),
                    item: Item::Request(stable.clone()),
                    label: "Duplicate".into(),
                };
                this.drop_item(&payload, Destination::BeforeRequest(first_stable), cx);
                assert!(
                    this.requests.iter().position(|d| d.id == second)
                        < this.requests.iter().position(|d| d.id == first)
                );
                this.undo_organization(cx);
                assert!(
                    this.requests.iter().position(|d| d.id == first)
                        < this.requests.iter().position(|d| d.id == second)
                );
                this.organize(Mode::NewFolder(None), w, cx);
                this.organization
                    .name
                    .update(cx, |f, cx| f.set_text("Billing", cx));
                this.apply_organization_name(w, cx);
                let other = this.folders.last().unwrap().id.clone();
                let original_project = this.projects.active.clone();
                let mut foreign = payload.clone();
                foreign.project = "foreign".into();
                this.drop_item(&foreign, Destination::Inside(other.clone()), cx);
                assert_ne!(this.draft(second).unwrap().folder.as_ref(), Some(&other));
                this.drop_item(&payload, Destination::Inside(other.clone()), cx);
                assert_eq!(this.draft(second).unwrap().folder.as_ref(), Some(&other));
                assert_eq!(this.projects.active, original_project);
                this.undo_organization(cx);
                assert_eq!(
                    this.draft(second).unwrap().folder.as_ref(),
                    Some(&collection)
                );
                this.remove_target(Target::Request(second), w, cx);
                this.undo_organization(cx);
                assert!(this.draft(second).is_some());
                for id in this.open_tabs.clone() {
                    this.close_tab(id, cx);
                }
                assert!(this.open_tabs.is_empty());
                this.select_collection(collection, cx);
                this.send_active(cx);
                assert!(this.history.is_empty());
                assert_eq!(this.matching_requests(cx).len(), 2);
                this.mark_dirty(cx);
                eprintln!("ACW_PROJECT_EDIT_DRAG_UNDO_ZERO_TABS_OK");
            }),
            "pmemory" => {
                assert_eq!(self.matching_requests(cx).len(), 2);
                let draft = self
                    .requests
                    .iter()
                    .find(|d| d.name == "List users")
                    .unwrap();
                assert_eq!(
                    draft.auth.token.read(cx).text(),
                    "fixture-secret-never-persist"
                );
                assert_eq!(
                    self.environments[0].variables[0].value,
                    "fixture-environment-secret"
                );
                assert!(self.open_tabs.is_empty());
                eprintln!("ACW_PROJECT_MEMORY_ISOLATION_OK");
            }
            "prestore" => {
                assert_eq!(self.matching_requests(cx).len(), 2);
                assert_eq!(self.folders.len(), 2);
                assert!(self.open_tabs.is_empty());
                let draft = self
                    .requests
                    .iter()
                    .find(|d| d.name == "List users")
                    .unwrap();
                assert!(draft.auth.token.read(cx).text().is_empty());
                assert!(self.environments[0].variables[0].value.is_empty());
                assert!(self.organization_undo.is_empty());
                eprintln!("ACW_PROJECT_RESTART_REDACTION_OK");
            }
            _ => return false,
        }
        cx.notify();
        true
    }
}
