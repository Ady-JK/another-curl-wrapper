//! Per-request settings, authentication choices, and their reveal toggles.

use acw::domain::{ApiKeyPlacement, AuthKind};
use gpui::Context;

use super::AcwApp;
use super::fields::FieldRole;
use super::request::AuthDraft;
use crate::ui::components::text_field::TextFieldStyle;

impl AcwApp {
    pub(super) fn new_auth_draft(cx: &mut Context<Self>) -> AuthDraft {
        Self::new_auth_draft_for(FieldRole::Setting, cx)
    }

    pub(super) fn new_auth_draft_for(role: FieldRole, cx: &mut Context<Self>) -> AuthDraft {
        let mut field = |placeholder: &'static str, style: TextFieldStyle| {
            Self::new_field(role, false, placeholder, style, "", cx)
        };
        AuthDraft {
            inherit: false,
            kind: AuthKind::None,
            username: field("Username", TextFieldStyle::mono()),
            password: field("Password", TextFieldStyle::secret()),
            token: field("Token", TextFieldStyle::secret()),
            key_name: field("Header or parameter name", TextFieldStyle::mono()),
            key_value: field("Key", TextFieldStyle::secret()),
            placement: ApiKeyPlacement::Header,
            reveal: false,
        }
    }

    pub(super) fn set_auth_kind(&mut self, id: u64, kind: AuthKind, cx: &mut Context<Self>) {
        if let Some(draft) = self.draft_mut(id) {
            draft.auth.kind = kind;
            draft.auth.inherit = false;
        }
        self.mark_dirty(cx);
        cx.notify();
    }

    /// Switches the secret fields between bullets and text.
    pub(super) fn toggle_auth_reveal(&mut self, id: u64, cx: &mut Context<Self>) {
        let Some(draft) = self.draft_mut(id) else {
            return;
        };
        draft.auth.reveal = !draft.auth.reveal;
        let masked = !draft.auth.reveal;
        for field in draft.auth.secret_fields() {
            field.update(cx, |field, cx| field.set_masked(masked, cx));
        }
        cx.notify();
    }

    pub(super) fn toggle_verify_tls(&mut self, id: u64, cx: &mut Context<Self>) {
        if let Some(draft) = self.draft_mut(id) {
            draft.verify_tls = !draft.verify_tls;
        }
        self.mark_dirty(cx);
        cx.notify();
    }

    pub(super) fn toggle_follow_redirects(&mut self, id: u64, cx: &mut Context<Self>) {
        if let Some(draft) = self.draft_mut(id) {
            draft.follow_redirects = !draft.follow_redirects;
        }
        self.mark_dirty(cx);
        cx.notify();
    }
}
