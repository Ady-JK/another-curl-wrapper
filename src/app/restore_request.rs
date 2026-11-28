//! Restore a single persisted draft, shared by startup and additive collection import.
use super::{
    AcwApp,
    request::{RowKind, RowState},
};
use acw::{
    domain::{ApiKeyPlacement, AuthKind, KeyValueRow, Method},
    persist::SavedRequest,
};
use gpui::Context;
impl AcwApp {
    pub(super) fn restore_draft(&mut self, request: &SavedRequest, cx: &mut Context<Self>) -> u64 {
        let method = Method::parse(&request.method).unwrap_or(Method::Get);
        let id = self.add_request(method, &request.url, &[], &request.body, cx);

        let rows: Vec<RowState> = request
            .headers
            .iter()
            .map(|row| {
                let saved_row = KeyValueRow {
                    enabled: row.enabled,
                    key: row.key.clone(),
                    value: row.value.clone(),
                };
                self.new_row(id, RowKind::Header, &saved_row, cx)
            })
            .collect();

        let timeout = request.timeout.clone();
        let username = request.auth.username.clone();
        let key_name = request.auth.key_name.clone();
        if let Some(draft) = self.draft_mut(id) {
            draft.stable_id = request.stable_id.clone();
            draft.name = request.name.clone();
            draft.folder = request.folder.clone();
            draft.headers = rows;
            draft.verify_tls = request.verify_tls;
            draft.follow_redirects = request.follow_redirects;
            draft.auth.inherit = request.auth_inherit;
            draft.auth.kind = AuthKind::from_key(&request.auth.kind);
            draft.auth.placement = ApiKeyPlacement::from_key(&request.auth.key_placement);
            let (timeout_field, username_field, key_name_field) = (
                draft.timeout.clone(),
                draft.auth.username.clone(),
                draft.auth.key_name.clone(),
            );
            timeout_field.update(cx, |field, cx| field.set_text(&timeout, cx));
            draft.response_limit.update(cx, |field, cx| {
                field.set_text(&request.response_limit_mib, cx)
            });
            username_field.update(cx, |field, cx| field.set_text(&username, cx));
            key_name_field.update(cx, |field, cx| field.set_text(&key_name, cx));
            for (field, reference) in [
                (
                    draft.auth.password.clone(),
                    request.auth.password_variable.as_deref(),
                ),
                (
                    draft.auth.token.clone(),
                    request.auth.token_variable.as_deref(),
                ),
                (
                    draft.auth.key_value.clone(),
                    request.auth.key_value_variable.as_deref(),
                ),
            ] {
                if let Some(name) = reference.filter(|name| acw::domain::valid_variable_name(name))
                {
                    field.update(cx, |field, cx| {
                        field.set_text(&format!("{{{{{name}}}}}"), cx)
                    });
                }
            }
        }
        let mut body = request.body_settings.clone().unwrap_or_default();
        if request.body_settings.is_none() {
            let content_type = request
                .headers
                .iter()
                .find(|h| h.enabled && h.key.eq_ignore_ascii_case("content-type"))
                .map(|h| h.value.to_ascii_lowercase())
                .unwrap_or_default();
            use acw::domain::body::BodyMode;
            if content_type.contains("json") {
                body.mode = BodyMode::Json;
                body.text_mode = BodyMode::Json;
            } else if content_type.contains("xml") {
                body.mode = BodyMode::Xml;
                body.text_mode = BodyMode::Xml;
            }
        }
        self.restore_body_editor(id, body, cx);
        id
    }
}
