//! Isolated native checks of auth editor transactions, resolution, Send, and restart.
use super::{
    AcwApp,
    organization::Target,
    scoped_auth::{AuthTarget, ScopeTarget},
};
use acw::domain::{Auth, AuthKind, Environment, Variable, organization::Folder};
use gpui::Context;
impl AcwApp {
    pub(super) fn debug_scoped_auth_step(
        &mut self,
        name: &str,
        arg: &str,
        cx: &mut Context<Self>,
    ) -> bool {
        match name {
            "scopeseed" => {
                let url = arg.to_owned();
                assert_eq!(url::Url::parse(&url).unwrap().host_str(), Some("127.0.0.1"));
                self.with_window(cx, move |this, w, cx| {
                    this.new_request(w, cx);
                    let root = this.active_draft().folder.clone().unwrap();
                    let nested = acw::domain::organization::new_id();
                    this.folders.push(Folder {
                        id: nested.clone(),
                        name: "Nested".into(),
                        parent: Some(root.clone()),
                    });
                    let id = this.active;
                    this.draft_mut(id).unwrap().folder = Some(nested);
                    this.active_draft()
                        .url
                        .update(cx, |f, cx| f.set_text(&url, cx));
                    this.shared_auth.project = Auth::Bearer {
                        token: "fixture-project-token".into(),
                    };
                    this.open_scope_settings(ScopeTarget::Collection(root.clone()), w, cx);
                    assert!(this.scope_editor.as_ref().unwrap().auth.inherit);
                    this.choose_auth(AuthTarget::Scope, Some(AuthKind::Bearer), cx);
                    this.scope_editor
                        .as_ref()
                        .unwrap()
                        .auth
                        .token
                        .update(cx, |f, cx| f.set_text("fixture-discard", cx));
                    this.close_overlay(w, cx);
                    assert!(!this.shared_auth.collections.contains_key(&root));
                    this.open_scope_settings(ScopeTarget::Collection(root.clone()), w, cx);
                    this.choose_auth(AuthTarget::Scope, Some(AuthKind::Bearer), cx);
                    this.scope_editor
                        .as_ref()
                        .unwrap()
                        .auth
                        .token
                        .update(cx, |f, cx| f.set_text("{{scope_token}}", cx));
                    this.save_scope_settings(w, cx);
                    assert!(this.scope_editor.is_none() && this.overlay.is_none());
                    this.environments = vec![Environment {
                        name: "Fixture".into(),
                        variables: vec![Variable {
                            name: "scope_token".into(),
                            value: "fixture-collection-token".into(),
                            secret: true,
                        }],
                    }];
                    this.active_environment = Some(0);
                    this.choose_auth(AuthTarget::Request(id), None, cx);
                    this.assert_scope_header("Bearer fixture-collection-token", cx);
                    // cURL text is checked without touching the machine's clipboard.
                    assert!(this.history.is_empty());
                    assert!(this.active_draft().in_flight.is_none());
                    // Duplicate and remove root collection policies together with their undo.
                    this.duplicate_folder(root.clone(), w, cx);
                    let copy = this
                        .folders
                        .iter()
                        .find(|f| f.parent.is_none() && f.id != root)
                        .unwrap()
                        .id
                        .clone();
                    assert_eq!(
                        this.shared_auth.collections.get(&copy),
                        this.shared_auth.collections.get(&root)
                    );
                    this.undo_organization(cx);
                    assert!(!this.shared_auth.collections.contains_key(&copy));
                    this.remove_target(Target::Folder(root.clone()), w, cx);
                    assert!(!this.shared_auth.collections.contains_key(&root));
                    this.undo_organization(cx);
                    assert!(this.shared_auth.collections.contains_key(&root));
                    this.open_request(id, cx);
                    this.assert_scope_header("Bearer fixture-collection-token", cx);
                    this.mark_dirty(cx);
                    eprintln!("ACW_SCOPE_TRANSACTIONS_DUPLICATE_DELETE_UNDO_OK");
                });
            }
            "scopeeditshow" => self.with_window(cx, |this, w, cx| {
                let root = acw::domain::collection_root(
                    &this.folders,
                    this.active_draft().folder.as_deref(),
                )
                .unwrap()
                .unwrap()
                .to_owned();
                this.open_scope_settings(ScopeTarget::Collection(root), w, cx);
            }),
            "scopekind" => {
                self.choose_auth(
                    AuthTarget::Scope,
                    if arg == "inherit" {
                        None
                    } else {
                        Some(AuthKind::from_key(arg))
                    },
                    cx,
                );
                if arg == "apikey" {
                    self.choose_auth_placement(
                        AuthTarget::Scope,
                        acw::domain::ApiKeyPlacement::Query,
                        cx,
                    );
                }
            }
            "scopereveal" => self.reveal_auth(AuthTarget::Scope, cx),
            "scopecancelcheck" => self.with_window(cx, |this, w, cx| {
                this.close_overlay(w, cx);
                this.assert_scope_header("Bearer fixture-collection-token", cx);
                assert!(this.history.is_empty());
                eprintln!("ACW_SCOPE_ALL_EDITOR_FORMS_CANCEL_OK");
            }),
            "scopemovecheck" => {
                use acw::domain::organization::drag::{Destination, Item};
                let other = acw::domain::organization::new_id();
                self.folders.push(Folder {
                    id: other.clone(),
                    name: "Other policy".into(),
                    parent: None,
                });
                self.shared_auth.collections.insert(
                    other.clone(),
                    Auth::Bearer {
                        token: "fixture-other-token".into(),
                    },
                );
                let payload = super::project_drag::ProjectDrag {
                    project: self.projects.active.clone().unwrap(),
                    item: Item::Request(self.active_draft().stable_id.clone()),
                    label: "Fixture".into(),
                };
                self.drop_item(&payload, Destination::Inside(other.clone()), cx);
                self.assert_scope_header("Bearer fixture-other-token", cx);
                self.undo_organization(cx);
                self.assert_scope_header("Bearer fixture-collection-token", cx);
                self.shared_auth.collections.remove(&other);
                self.folders.retain(|f| f.id != other);
                // An organization undo must preserve later project-auth edits.
                self.remember_organization();
                let original = self.shared_auth.project.clone();
                self.shared_auth.project = Auth::None;
                self.undo_organization(cx);
                assert_eq!(self.shared_auth.project, Auth::None);
                self.shared_auth.project = original;
                self.mark_dirty(cx);
                eprintln!("ACW_SCOPE_MOVE_AND_LATER_AUTH_EDIT_UNDO_OK");
            }
            "scopeassert" => self.assert_scope_header(arg, cx),
            "scopeproject" => {
                let root = acw::domain::collection_root(
                    &self.folders,
                    self.active_draft().folder.as_deref(),
                )
                .unwrap()
                .unwrap()
                .to_owned();
                self.shared_auth.collections.remove(&root);
                self.choose_auth(AuthTarget::Request(self.active), None, cx);
                self.assert_scope_header("Bearer fixture-project-token", cx);
            }
            "scopeoverride" => {
                self.choose_auth(AuthTarget::Request(self.active), Some(AuthKind::Basic), cx);
                let auth = &self.active_draft().auth;
                auth.username.update(cx, |f, cx| f.set_text("fixture", cx));
                auth.password.update(cx, |f, cx| f.set_text("password", cx));
            }
            "scopenone" => {
                self.choose_auth(AuthTarget::Request(self.active), Some(AuthKind::None), cx)
            }
            "scopeinherit" => self.choose_auth(AuthTarget::Request(self.active), None, cx),
            "scopeemptycheck" => {
                assert!(self.shared_auth.collections.is_empty());
                assert_eq!(self.shared_auth.project, Auth::None);
                eprintln!("ACW_SCOPE_OTHER_PROJECT_EMPTY_OK");
            }
            "scopememory" => {
                self.assert_scope_header("Bearer fixture-project-token", cx);
                eprintln!("ACW_SCOPE_PROJECT_MEMORY_ISOLATION_OK");
            }
            "scoperestore" => {
                assert!(self.active_draft().auth.inherit);
                assert!(
                    matches!(&self.shared_auth.project,Auth::Bearer {token} if token.is_empty())
                );
                assert!(self.environments[0].variables[0].value.is_empty());
                assert!(self.history.is_empty());
                eprintln!("ACW_SCOPE_RESTART_SHAPES_NO_SECRETS_OK");
            }
            "scopepicker" => {
                let id = self.projects.catalog.projects[0].id.clone();
                self.with_window(cx, move |this, w, cx| this.open_project_settings(id, w, cx));
            }
            "scopepickercheck" => {
                assert!(self.projects.active.is_some());
                assert!(matches!(
                    self.scope_editor.as_ref().map(|e| &e.target),
                    Some(ScopeTarget::Project)
                ));
                self.with_window(cx, |this, w, cx| this.close_overlay(w, cx));
                eprintln!("ACW_SCOPE_PICKER_SETTINGS_OK");
            }
            _ => return false,
        }
        cx.notify();
        true
    }
    fn assert_scope_header(&self, expected: &str, cx: &gpui::App) {
        let spec = self.build_request_spec(self.active, cx).unwrap();
        let actual = spec
            .headers
            .iter()
            .find(|h| h.name.eq_ignore_ascii_case("authorization"))
            .map_or("", |h| h.value.as_str());
        assert!(
            actual == expected,
            "effective auth did not match the fixture"
        );
        let curl = acw::export::to_curl(&spec);
        assert!(expected.is_empty() || curl.contains(expected));
    }
}
