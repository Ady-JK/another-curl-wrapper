//! Disposable native authoring-to-wire and restart verification.
use super::{AcwApp, request::RequestTab};
use acw::domain::{
    Environment, Method, Variable,
    body::{BodyMode, PartKind},
};
use gpui::{Context, ScrollStrategy};
const JSON: &str = r#"{"number":129.00,"name":"local","active":true}"#;
impl AcwApp {
    pub(super) fn debug_body_step(
        &mut self,
        name: &str,
        arg: &str,
        cx: &mut Context<Self>,
    ) -> bool {
        if name != "bodytest" {
            return false;
        }
        let id = self.active;
        match arg {
            "setup" => {
                let url = std::env::var("ACW_BODY_URL").unwrap();
                assert_eq!(url::Url::parse(&url).unwrap().host_str(), Some("127.0.0.1"));
                let id = self.add_request(Method::Post, &url, &[], "", cx);
                self.open_request(id, cx);
                self.draft_mut(id).unwrap().request_tab = RequestTab::Body;
            }
            "json" => {
                self.set_body_mode(id, BodyMode::Json, cx);
                self.draft(id)
                    .unwrap()
                    .body
                    .update(cx, |f, cx| f.set_text(JSON, cx));
                self.body_changed(id, cx);
            }
            "jsoncheck" => {
                assert_eq!(
                    self.active_draft().body_editor.check.unwrap().kind,
                    acw::format::authoring::CheckKind::Valid
                );
                assert_eq!(
                    self.build_request_spec(id, cx).unwrap().body.unwrap(),
                    JSON.as_bytes()
                );
                eprintln!("ACW_BODY_JSON_ASSIST_OK");
            }
            "form" => {
                self.set_body_mode(id, BodyMode::UrlEncoded, cx);
                for value in ["a+b & café", ""] {
                    self.add_body_row(id, false, cx);
                    let row = self.draft(id).unwrap().body_editor.form.last().unwrap();
                    row.row.key.update(cx, |f, cx| f.set_text("tag", cx));
                    row.row.value.update(cx, |f, cx| f.set_text(value, cx));
                }
            }
            "multipart" => {
                self.set_body_mode(id, BodyMode::Multipart, cx);
                self.add_body_row(id, true, cx);
                let row = self
                    .draft(id)
                    .unwrap()
                    .body_editor
                    .multipart
                    .last()
                    .unwrap();
                row.row.key.update(cx, |f, cx| f.set_text("note", cx));
                row.row
                    .value
                    .update(cx, |f, cx| f.set_text("@literal;type=text/plain", cx));
                self.add_body_row(id, true, cx);
                let row = self
                    .draft_mut(id)
                    .unwrap()
                    .body_editor
                    .multipart
                    .last_mut()
                    .unwrap();
                row.kind = PartKind::File;
                let rid = row.row.id;
                row.row.key.update(cx, |f, cx| f.set_text("file", cx));
                self.read_body_file(
                    id,
                    Some(rid),
                    std::env::var_os("ACW_BODY_FILE").unwrap().into(),
                    cx,
                );
            }
            "binary" => {
                self.set_body_mode(id, BodyMode::Binary, cx);
                self.read_body_file(
                    id,
                    None,
                    std::env::var_os("ACW_BODY_FILE").unwrap().into(),
                    cx,
                );
                assert!(self.build_request_spec(id, cx).is_err());
            }
            "pendingcheck" => {
                assert!(self.build_request_spec(id, cx).is_err());
            }
            "filecheck" => {
                let d = self.active_draft();
                assert!(self.build_request_spec(id, cx).unwrap().upload.is_some());
                assert_eq!(d.body.read(cx).text(), JSON);
                assert!(!d.body_editor.file_pending);
                assert!(d.body_editor.multipart.iter().all(|r| !r.pending));
                eprintln!("ACW_BODY_FILE_SELECTED_WITHOUT_READING_CONTENT_OK");
            }
            "preserved" => {
                let d = self.active_draft();
                assert_eq!(d.body.read(cx).text(), JSON);
                assert_eq!(d.body_editor.form.len(), 2);
                assert_eq!(
                    d.body_editor.form[0].row.value.read(cx).text(),
                    "a+b & café"
                );
                assert!(d.body_editor.multipart[1].file.is_some());
                assert!(d.body_editor.settings.file.is_some());
                eprintln!("ACW_BODY_DRAFT_PRESERVATION_OK");
            }
            "scroll" => {
                self.set_body_mode(id, BodyMode::UrlEncoded, cx);
                for _ in self.active_draft().body_editor.form.len()..120 {
                    self.add_body_row(id, false, cx);
                }
                self.active_draft()
                    .body_editor
                    .form_scroll
                    .scroll_to_item(119, ScrollStrategy::Bottom);
            }
            "scrollplain" => self.set_body_mode(id, BodyMode::Text, cx),
            "scrolljson" | "scrollxml" => {
                let mode = if arg == "scrolljson" {
                    BodyMode::Json
                } else {
                    BodyMode::Xml
                };
                self.set_body_mode(id, mode, cx);
                let source = if mode == BodyMode::Json {
                    format!(
                        "[\n{}\n]",
                        (0..3000)
                            .map(|i| format!(
                                "  {{\"id\":{i},\"name\":\"local ☕\",\"active\":true}}{}\n",
                                if i == 2999 { "" } else { "," }
                            ))
                            .collect::<String>()
                    )
                } else {
                    format!(
                        "<root>\n{}</root>",
                        (0..3000)
                            .map(|i| format!("  <row id=\"{i}\">local ☕</row>\n"))
                            .collect::<String>()
                    )
                };
                self.active_draft()
                    .body
                    .update(cx, |f, cx| f.set_text(&source, cx));
                self.body_changed(id, cx);
            }
            "scrollbinary" => self.set_body_mode(id, BodyMode::Binary, cx),
            "scrollmulti" => {
                self.set_body_mode(id, BodyMode::Multipart, cx);
                for _ in self.active_draft().body_editor.multipart.len()..120 {
                    self.add_body_row(id, true, cx);
                }
            }
            "scrollcheck" => {
                let (start, end) = self
                    .active_draft()
                    .body_editor
                    .last_range
                    .get()
                    .expect("rendered rows");
                assert_eq!(end, 120);
                assert!(start > 0 && end - start < 32);
                eprintln!("ACW_BODY_VIRTUAL_FORM_SCROLL_OK");
            }
            "completion" => {
                self.set_body_mode(id, BodyMode::Json, cx);
                self.environments = vec![Environment {
                    name: "Fixture".into(),
                    variables: vec![
                        Variable {
                            name: "project_url".into(),
                            value: "local".into(),
                            secret: false,
                        },
                        Variable {
                            name: "project_token".into(),
                            value: "session-secret".into(),
                            secret: true,
                        },
                    ],
                }];
                self.active_environment = Some(0);
                self.draft(id)
                    .unwrap()
                    .body
                    .update(cx, |f, cx| f.set_text(r#"{"url":"{{pro"#, cx));
                let (context, rev, names) = self.body_completions(id, cx).unwrap();
                assert_eq!(names.len(), 2);
                self.with_window(cx, move |this, w, cx| {
                    this.complete_body_variable(id, context, rev, "project_url".into(), w, cx)
                });
            }
            "completioncheck" => {
                assert_eq!(
                    self.active_draft().body.read(cx).text(),
                    r#"{"url":"{{project_url}}"#
                );
                eprintln!("ACW_BODY_COMPLETION_OK");
            }
            "stale" => {
                let row = self.active_draft().body_editor.multipart[1].row.id;
                self.read_body_file(
                    id,
                    Some(row),
                    std::env::var_os("ACW_BODY_FILE").unwrap().into(),
                    cx,
                );
                self.remove_body_row(id, row, true, cx);
            }
            "stalecheck" => {
                assert_eq!(self.active_draft().body_editor.multipart.len(), 1);
                assert!(self.active_draft().body_editor.multipart[0].file.is_none());
                eprintln!("ACW_BODY_STALE_SELECTION_REJECTED_OK");
            }
            "suspend" => {
                self.read_body_file(
                    id,
                    None,
                    std::env::var_os("ACW_BODY_FILE").unwrap().into(),
                    cx,
                );
                self.leave_project(cx);
            }
            "suspendcheck" => {
                let project = self.projects.catalog.projects[0].id.clone();
                let session = self.projects.sessions.get(&project).unwrap();
                assert!(session.requests.iter().all(|d| !d.body_editor.file_pending
                    && d.body_editor.multipart.iter().all(|r| !r.pending)));
                self.select_project(project, cx);
                eprintln!("ACW_BODY_SUSPEND_CANCELS_PENDING_OK");
            }
            "duplicate" => self.with_window(cx, move |this, w, cx| {
                this.duplicate_request(id, w, cx);
                let duplicate = this.active;
                assert_ne!(duplicate, id);
                assert!(this.active_draft().body_editor.settings.file.is_some());
                this.active_draft().body_editor.form[0]
                    .row
                    .value
                    .update(cx, |f, cx| f.set_text("Independent copy", cx));
                assert_eq!(
                    this.draft(id).unwrap().body_editor.form[0]
                        .row
                        .value
                        .read(cx)
                        .text(),
                    "a+b & café"
                );
                this.undo_organization(cx);
                this.open_request(id, cx);
                eprintln!("ACW_BODY_DUPLICATE_UNDO_OK");
            }),
            "deletepending" => {
                self.read_body_file(
                    id,
                    None,
                    std::env::var_os("ACW_BODY_FILE").unwrap().into(),
                    cx,
                );
                self.with_window(cx, move |this, w, cx| {
                    this.remove_target(super::organization::Target::Request(id), w, cx);
                    this.undo_organization(cx);
                    this.open_request(id, cx);
                    assert!(!this.active_draft().body_editor.file_pending);
                    assert!(this.active_draft().body_editor.settings.file.is_some());
                    eprintln!("ACW_BODY_DELETE_PENDING_UNDO_OK");
                });
            }
            "choicecancel" => {
                self.read_body_file(
                    id,
                    None,
                    std::env::var_os("ACW_BODY_FILE").unwrap().into(),
                    cx,
                );
                assert!(self.active_draft().body_editor.file_pending);
                self.begin_body_file_choice(id, None).unwrap();
                assert!(!self.active_draft().body_editor.file_pending);
                assert!(self.active_draft().body_editor.settings.file.is_some());
                eprintln!("ACW_BODY_CANCELED_CHOICE_KEEPS_READY_FILE_OK");
            }
            "save" => {
                self.set_body_mode(id, BodyMode::Binary, cx);
                self.add_body_row(id, false, cx);
                let row = self.active_draft().body_editor.form.last().unwrap();
                row.row.key.update(cx, |f, cx| f.set_text("token", cx));
                row.row
                    .value
                    .update(cx, |f, cx| f.set_text("literal-private-form-value", cx));
                let rowid = row.row.id;
                self.toggle_body_row(id, rowid, false, cx);
                self.add_body_row(id, true, cx);
                self.draft_mut(id)
                    .unwrap()
                    .body_editor
                    .multipart
                    .last_mut()
                    .unwrap()
                    .kind = PartKind::File;
                self.mark_dirty(cx);
                eprintln!("ACW_BODY_SAVE_READY");
            }
            "restore" => {
                let d = self
                    .requests
                    .iter()
                    .find(|d| d.body_editor.settings.mode == BodyMode::Binary)
                    .unwrap();
                assert!(d.body_editor.settings.file.is_none());
                assert!(d.body_editor.multipart.iter().all(|r| r.file.is_none()));
                assert!(
                    d.body_editor
                        .form
                        .iter()
                        .any(|r| r.row.key.read(cx).text() == "token"
                            && r.row.value.read(cx).text().is_empty())
                );
                assert!(self.build_request_spec(d.id, cx).is_err());
                eprintln!("ACW_BODY_RESTART_REDACTION_AND_RESELECT_OK");
            }
            _ => panic!("unknown body fixture"),
        }
        cx.notify();
        true
    }
}
