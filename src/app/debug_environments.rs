//! Fixture-only scripted verification of the native environment editor.
use super::AcwApp;
use gpui::Context;

impl AcwApp {
    pub(super) fn debug_environment_step(
        &mut self,
        name: &str,
        argument: &str,
        cx: &mut Context<Self>,
    ) -> bool {
        match name {
            "envrestorecheck" => {
                let saved = self.snapshot(cx).redacted();
                let count = self.requests.len();
                self.requests.clear();
                self.open_tabs.clear();
                self.restore(saved, cx);
                assert_eq!(self.requests.len(), count);
                assert_eq!(
                    self.active_draft().auth.token.read(cx).text(),
                    "{{access_token}}"
                );
                assert!(
                    self.build_request_spec(self.active, cx).is_err(),
                    "restored secret must be supplied again"
                );
                eprintln!("ACW_ENV_RESTORE_CHECK_OK");
            }
            "envopen" => {
                self.with_window(cx, |this, window, cx| this.open_environments(window, cx))
            }
            "envnew" => self.new_environment(cx),
            "envname" => self
                .environment_editor
                .name
                .update(cx, |field, cx| field.set_text(argument, cx)),
            "envselect" => self.select_environment(argument.parse().ok(), cx),
            "envvar" => {
                let (key, value) = argument.split_once('=').expect("fixture key=value");
                self.add_variable(cx);
                let row = self.environment_editor.rows.last().expect("new variable");
                row.name.update(cx, |field, cx| field.set_text(key, cx));
                row.value.update(cx, |field, cx| field.set_text(value, cx));
                self.environment_changed(cx);
            }
            "envsave" => self.with_window(cx, |this, window, cx| {
                this.save_environments(window, cx);
                assert!(this.overlay.is_none(), "valid environment must save");
                assert!(
                    this.environment_editor.rows.is_empty()
                        && this.environment_editor.draft.is_empty(),
                    "editor clears transient data"
                );
                eprintln!("ACW_ENV_SAVE_CHECK_OK");
            }),
            "envreject" => self.with_window(cx, |this, window, cx| {
                let before = this.environments.clone();
                this.save_environments(window, cx);
                assert!(
                    this.environment_editor.error.is_some(),
                    "invalid definitions must be rejected"
                );
                assert!(this.environments == before, "invalid edits must not apply");
                eprintln!("ACW_ENV_VALIDATION_CHECK_OK");
            }),
            "envcancel" => self.with_window(cx, |this, window, cx| {
                let before = this.environments.clone();
                this.close_overlay(window, cx);
                assert!(this.environments == before && this.environment_editor.rows.is_empty());
                eprintln!("ACW_ENV_CANCEL_CHECK_OK");
            }),
            "envrequest" => {
                let id = self.add_request(
                    acw::domain::Method::Post,
                    "{{base_url}}/echo?source={{source}}",
                    &[("X-Source", "{{source}}")],
                    "{\"source\":\"{{source}}\"}",
                    cx,
                );
                self.open_request(id, cx);
                self.set_auth_kind(id, acw::domain::AuthKind::Bearer, cx);
                self.active_draft()
                    .auth
                    .token
                    .update(cx, |field, cx| field.set_text("{{access_token}}", cx));
                let spec = self
                    .build_request_spec(self.active, cx)
                    .expect("resolved fixture request");
                assert!(
                    spec.url.host_str() == Some("127.0.0.1"),
                    "fixture request must use loopback"
                );
                let json = serde_json::to_string(&self.snapshot(cx).redacted())
                    .expect("redacted workspace");
                assert!(!json.contains("fixture-environment-secret"));
                assert_eq!(
                    self.snapshot(cx)
                        .requests
                        .last()
                        .and_then(|request| request.auth.token_variable.as_deref()),
                    Some("access_token")
                );
                assert!(
                    self.active_draft()
                        .url
                        .read(cx)
                        .text()
                        .contains("{{base_url}}")
                );
                eprintln!("ACW_ENV_REQUEST_CHECK_OK");
            }
            _ => return false,
        }
        true
    }
}
