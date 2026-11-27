//! Transactional project/collection editors and the single Send/cURL auth resolution path.
use super::{AcwApp, fields::FieldRole, overlay::Overlay, request::AuthDraft};
use acw::domain::{ApiKeyPlacement, Auth, AuthKind, AuthOrigin, RequestSpec, collection_root};
use gpui::{App, Context, Window};
#[derive(Clone, PartialEq, Eq)]
pub(super) enum ScopeTarget {
    Project,
    Collection(String),
}
pub(super) struct ScopeEditor {
    pub target: ScopeTarget,
    pub auth: AuthDraft,
}
#[derive(Clone, Copy)]
pub(super) enum AuthTarget {
    Request(u64),
    Scope,
}
impl AcwApp {
    pub(super) fn build_request_spec(&self, id: u64, cx: &App) -> Result<RequestSpec, String> {
        let draft = self.draft(id).ok_or("Request no longer exists.")?;
        let local = draft.auth.to_auth(cx);
        let effective = self.shared_auth.resolve(
            (!draft.auth.inherit).then_some(&local),
            draft.folder.as_deref(),
            &self.folders,
        )?;
        draft.build_spec(cx, self.selected_environment(), effective.auth.clone())
    }
    pub(super) fn inherited_auth_label(&self, folder: Option<&str>) -> String {
        match self.shared_auth.resolve(None, folder, &self.folders) {
            Ok(e) => {
                let source = match e.origin {
                    AuthOrigin::Collection(id) => self
                        .folders
                        .iter()
                        .find(|f| f.id == id)
                        .map_or("Collection", |f| f.name.as_str()),
                    _ => self.project_name(),
                };
                format!(
                    "{} · {}",
                    source,
                    if e.auth.kind() == AuthKind::None {
                        "No auth"
                    } else {
                        e.auth.kind().label()
                    }
                )
            }
            Err(_) => "Missing collection · cannot send".into(),
        }
    }
    pub(super) fn open_project_settings(
        &mut self,
        id: String,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.projects.active.as_ref() == Some(&id) {
            self.open_scope_settings(ScopeTarget::Project, w, cx);
        } else {
            self.close_overlay(w, cx);
            self.pending_project_settings = Some(id.clone());
            self.select_project(id, cx);
        }
    }
    pub(super) fn open_scope_settings(
        &mut self,
        target: ScopeTarget,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.projects.active.is_none() {
            return;
        }
        let value = match &target {
            ScopeTarget::Project => Some(self.shared_auth.project.clone()),
            ScopeTarget::Collection(id) => {
                if !self
                    .folders
                    .iter()
                    .any(|f| &f.id == id && f.parent.is_none())
                {
                    return;
                }
                self.shared_auth.collections.get(id).cloned()
            }
        };
        self.close_overlay(w, cx);
        let mut auth = Self::new_auth_draft_for(FieldRole::ScopeAuth, cx);
        auth.inherit = value.is_none();
        let value = value.unwrap_or_default();
        auth.kind = value.kind();
        match value {
            Auth::None => {}
            Auth::Basic { username, password } => {
                auth.username.update(cx, |f, cx| f.set_text(&username, cx));
                auth.password.update(cx, |f, cx| f.set_text(&password, cx));
            }
            Auth::Bearer { token } => {
                auth.token.update(cx, |f, cx| f.set_text(&token, cx));
            }
            Auth::ApiKey {
                name,
                value,
                placement,
            } => {
                auth.key_name.update(cx, |f, cx| f.set_text(&name, cx));
                auth.key_value.update(cx, |f, cx| f.set_text(&value, cx));
                auth.placement = placement;
            }
        }
        self.scope_editor = Some(ScopeEditor { target, auth });
        self.overlay = Some(Overlay::ScopeSettings);
        w.focus(&self.focus_handle);
        cx.notify();
    }
    pub(super) fn manage_request_auth(&mut self, id: u64, w: &mut Window, cx: &mut Context<Self>) {
        let target = self
            .draft(id)
            .and_then(|d| {
                collection_root(&self.folders, d.folder.as_deref())
                    .ok()
                    .flatten()
            })
            .map(|id| ScopeTarget::Collection(id.into()))
            .unwrap_or(ScopeTarget::Project);
        self.open_scope_settings(target, w, cx);
    }
    pub(super) fn save_scope_settings(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.scope_editor.take() else {
            return;
        };
        let value = editor.auth.to_auth(cx);
        match editor.target {
            ScopeTarget::Project => self.shared_auth.project = value,
            ScopeTarget::Collection(id) => {
                if !self
                    .folders
                    .iter()
                    .any(|f| f.id == id && f.parent.is_none())
                {
                    self.close_overlay(w, cx);
                    return;
                }
                if editor.auth.inherit {
                    self.shared_auth.collections.remove(&id);
                } else {
                    self.shared_auth.collections.insert(id, value);
                }
            }
        }
        self.close_overlay(w, cx);
        self.mark_dirty(cx);
        self.show_toast("Authentication settings saved", cx);
    }
    fn auth_editor_mut(&mut self, target: AuthTarget) -> Option<&mut AuthDraft> {
        match target {
            AuthTarget::Request(id) => self.draft_mut(id).map(|d| &mut d.auth),
            AuthTarget::Scope => self.scope_editor.as_mut().map(|e| &mut e.auth),
        }
    }
    pub(super) fn choose_auth(
        &mut self,
        target: AuthTarget,
        kind: Option<AuthKind>,
        cx: &mut Context<Self>,
    ) {
        if let (AuthTarget::Request(id), Some(kind)) = (target, kind) {
            self.set_auth_kind(id, kind, cx);
            return;
        }
        // Project is the root scope and cannot inherit.
        if matches!(target, AuthTarget::Scope)
            && kind.is_none()
            && self
                .scope_editor
                .as_ref()
                .is_some_and(|e| e.target == ScopeTarget::Project)
        {
            return;
        }
        if let Some(auth) = self.auth_editor_mut(target) {
            auth.inherit = kind.is_none();
            if let Some(kind) = kind {
                auth.kind = kind;
            }
        }
        if matches!(target, AuthTarget::Request(_)) {
            self.mark_dirty(cx);
        }
        cx.notify();
    }
    pub(super) fn choose_auth_placement(
        &mut self,
        target: AuthTarget,
        placement: ApiKeyPlacement,
        cx: &mut Context<Self>,
    ) {
        if let Some(auth) = self.auth_editor_mut(target) {
            auth.placement = placement;
        }
        if matches!(target, AuthTarget::Request(_)) {
            self.mark_dirty(cx);
        }
        cx.notify();
    }
    pub(super) fn reveal_auth(&mut self, target: AuthTarget, cx: &mut Context<Self>) {
        if let AuthTarget::Request(id) = target {
            self.toggle_auth_reveal(id, cx);
            return;
        }
        if let Some(auth) = self.auth_editor_mut(target) {
            auth.reveal = !auth.reveal;
            let masked = !auth.reveal;
            for field in auth.secret_fields() {
                field.update(cx, |f, cx| f.set_masked(masked, cx));
            }
        }
        cx.notify();
    }
}
