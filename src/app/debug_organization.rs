//! Fixture-only native controller E2E: use `orgcheck` with saving disabled.
use super::{
    AcwApp,
    organization::{OrganizationMode as Mode, Target},
    request::RowKind,
};
use gpui::Context;
impl AcwApp {
    pub(super) fn debug_organization_step(&mut self, name: &str, cx: &mut Context<Self>) -> bool {
        match name {
            "orgcancelstart" => {
                let id = self.add_request(
                    acw::domain::Method::Get,
                    "http://127.0.0.1:8080/delay/500",
                    &[],
                    "",
                    cx,
                );
                self.open_request(id, cx);
                self.send_active(cx);
                return true;
            }
            "orgcancelremove" => {
                assert!(self.active_draft().in_flight.is_some());
                self.with_window(cx, |this, window, cx| {
                    let id = this.active;
                    this.remove_target(Target::Request(id), window, cx);
                    this.undo_organization(cx);
                    assert_eq!(this.active, id);
                    assert!(this.active_draft().in_flight.is_none());
                });
                return true;
            }
            "orgcancelassert" => {
                assert!(self.history.newest_for(self.active).is_none());
                assert!(self.active_draft().in_flight.is_none());
                eprintln!("ACW_REMOVE_IN_FLIGHT_OK");
                return true;
            }
            _ => {}
        }
        if name == "orgpersistcheck" {
            assert_eq!(self.requests.len(), 1);
            assert_eq!(self.active_draft().name, "List users");
            assert_eq!(self.folders.len(), 2);
            assert!(self.active_draft().folder.is_some());
            assert!(self.active_draft().auth.token.read(cx).text().is_empty());
            assert!(self.organization_undo.is_empty());
            eprintln!("ACW_ORGANIZATION_RELAUNCH_OK");
            return true;
        }
        if name != "orgcheck" {
            return false;
        }
        self.with_window(cx, |this, window, cx| {
            let count = this.requests.len();
            let original = this.active;
            let stable = this.active_draft().stable_id.clone();
            this.organize(Mode::Rename(Target::Request(original)), window, cx);
            this.organization
                .name
                .update(cx, |f, cx| f.set_text("List users", cx));
            this.apply_organization_name(window, cx);
            assert_eq!(this.active_draft().label(cx), "List users");
            assert_eq!(this.active_draft().stable_id, stable);
            this.search.update(cx, |f, cx| f.set_text("list users", cx));
            assert_eq!(this.matching_requests(cx), vec![original]);
            this.search.update(cx, |f, cx| f.set_text("", cx));
            this.organize(Mode::NewFolder(None), window, cx);
            this.organization
                .name
                .update(cx, |f, cx| f.set_text("API", cx));
            this.apply_organization_name(window, cx);
            let parent = this.folders.last().unwrap().id.clone();
            this.organize(Mode::NewFolder(Some(parent.clone())), window, cx);
            this.organization
                .name
                .update(cx, |f, cx| f.set_text("Users", cx));
            this.apply_organization_name(window, cx);
            let folder = this.folders.last().unwrap().id.clone();
            assert!(!this.can_move(&Target::Folder(parent.clone()), Some(&folder)));
            this.new_request_in_folder(Some(folder.clone()), window, cx);
            let created = this.active;
            assert_eq!(this.active_draft().folder.as_deref(), Some(folder.as_str()));
            this.undo_organization(cx);
            assert!(this.draft(created).is_none());
            assert_eq!(this.active, original);
            this.duplicate_folder(parent.clone(), window, cx);
            assert_eq!(this.folders.len(), 4);
            this.undo_organization(cx);
            assert_eq!(this.folders.len(), 2);
            this.move_target(Target::Request(original), Some(folder.clone()), window, cx);
            assert_eq!(this.active_draft().folder.as_deref(), Some(folder.as_str()));
            this.undo_organization(cx);
            assert!(this.active_draft().folder.is_none());
            this.move_target(Target::Request(original), Some(folder.clone()), window, cx);
            this.duplicate_folder(parent.clone(), window, cx);
            assert_eq!(this.requests.len(), count + 1);
            this.undo_organization(cx);
            assert_eq!(this.requests.len(), count);
            this.active_draft()
                .auth
                .token
                .update(cx, |f, cx| f.set_text("FIXTURE_ONLY_SECRET", cx));
            this.duplicate_request(original, window, cx);
            let duplicate = this.active;
            assert_ne!(duplicate, original);
            assert_ne!(this.active_draft().stable_id, stable);
            assert_eq!(this.active_draft().name, "List users copy");
            assert_eq!(
                this.active_draft().auth.token.read(cx).text(),
                "FIXTURE_ONLY_SECRET"
            );
            this.active_draft()
                .url
                .update(cx, |f, cx| f.set_text("http://127.0.0.1/independent", cx));
            assert_ne!(
                this.active_draft().url.read(cx).text(),
                this.draft(original).unwrap().url.read(cx).text()
            );
            assert_eq!(
                this.active_draft().key_values(RowKind::Header, cx),
                this.draft(original)
                    .unwrap()
                    .key_values(RowKind::Header, cx)
            );
            this.undo_organization(cx);
            assert!(this.draft(duplicate).is_none());
            this.remove_target(Target::Folder(parent.clone()), window, cx);
            assert!(this.draft(original).is_none());
            assert!(this.folders.is_empty());
            this.undo_organization(cx);
            assert_eq!(this.requests.len(), count);
            assert_eq!(
                this.draft(original).unwrap().auth.token.read(cx).text(),
                "FIXTURE_ONLY_SECRET"
            );
            assert_eq!(this.folders.len(), 2);
            assert_eq!(this.active, original);
            let saved = this.snapshot(cx).redacted();
            assert!(
                !serde_json::to_string(&saved)
                    .unwrap()
                    .contains("FIXTURE_ONLY_SECRET")
            );
            this.requests.clear();
            this.open_tabs.clear();
            this.organization_undo.clear();
            this.restore(saved, cx);
            assert_eq!(this.active_draft().stable_id, stable);
            assert_eq!(this.active_draft().name, "List users");
            assert_eq!(this.active_draft().folder.as_deref(), Some(folder.as_str()));
            assert!(this.active_draft().auth.token.read(cx).text().is_empty());
            // Deleting the final draft creates a valid placeholder; undo removes it.
            while this.requests.len() > 1 {
                let id = this.requests.last().unwrap().id;
                this.remove_target(Target::Request(id), window, cx);
            }
            let id = this.active;
            this.remove_target(Target::Request(id), window, cx);
            assert_eq!(this.requests.len(), 1);
            assert_ne!(this.active, id);
            this.undo_organization(cx);
            assert_eq!(this.requests.len(), 1);
            assert_eq!(this.active, id);
            assert!(this.history.is_empty());
            assert!(this.requests.iter().all(|d| d.in_flight.is_none()));
            eprintln!("ACW_ORGANIZATION_E2E_OK");
        });
        true
    }
}
