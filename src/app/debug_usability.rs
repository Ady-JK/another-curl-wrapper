//! Disposable controller fixtures for tab lifecycle and explicit JSON formatting.
use super::{AcwApp, request::RequestTab, tab_tools::TabDrag};
use acw::domain::{Method, tab_tools::CloseTabs};
use gpui::Context;
const JSON: &str = r#"{"b":129.00,"token":"fixture-format-secret","a":[1,2]}"#;
impl AcwApp {
    pub(super) fn debug_usability_step(
        &mut self,
        name: &str,
        arg: &str,
        cx: &mut Context<Self>,
    ) -> bool {
        match name {
            "bodyfont" => {
                self.set_font_size(
                    super::appearance::FontTarget::Editor,
                    arg.parse().unwrap(),
                    cx,
                );
            }
            "comfortsend" => {
                let url = url::Url::parse(arg).expect("fixture URL");
                assert_eq!(url.host_str(), Some("127.0.0.1"));
                let id = self.active;
                self.open_request(id, cx);
                self.active_draft()
                    .url
                    .clone()
                    .update(cx, |f, cx| f.set_text(arg, cx));
                self.send_active(cx);
            }
            "comfortresponse" => {
                assert!(self.active_draft().in_flight.is_none());
                let body = self
                    .active_draft()
                    .shown_body
                    .as_ref()
                    .expect("prepared response");
                assert!(
                    body.indexed.is_some(),
                    "long lines use the bounded indexed viewer"
                );
                assert!(
                    body.rows(0..body.row_count())
                        .iter()
                        .all(|r| r.text.len() <= acw::format::MAX_ROW_BYTES)
                );
                assert!(body.measure_line < body.row_count());
                assert_eq!(crate::ui::theme::editor_size(), gpui::px(18.));
                eprintln!("ACW_LARGE_LINE_LIVE_THEME_RESPONSE_OK");
            }
            "comfortclose" => {
                self.close_tab(self.active, cx);
                assert!(self.open_tabs.is_empty());
            }

            "tabcheck" => self.with_window(cx, |this, w, cx| {
                let ids: Vec<_> = this
                    .requests
                    .iter()
                    .filter(|d| Some(d.id) != this.projects.scratch)
                    .map(|d| d.id)
                    .collect();
                assert_eq!(ids.len(), 2);
                this.open_request(ids[0], cx);
                this.open_request(ids[1], cx);
                this.new_request(w, cx);
                let third = this.active;
                let drag = TabDrag {
                    project: this.projects.active.clone().unwrap(),
                    id: third,
                    label: "Fixture".into(),
                };
                this.reorder_open_tab(&drag, ids[0], cx);
                assert_eq!(this.open_tabs, vec![third, ids[0], ids[1]]);
                let before = this.open_tabs.clone();
                let foreign = TabDrag {
                    project: "foreign".into(),
                    ..drag
                };
                this.reorder_open_tab(&foreign, ids[0], cx);
                assert_eq!(this.open_tabs, before);
                this.close_tab_group(ids[0], CloseTabs::Right, cx);
                assert_eq!(this.open_tabs, vec![third, ids[0]]);
                this.reopen_tab(cx);
                assert_eq!(this.open_tabs, vec![third, ids[0], ids[1]]);
                this.close_tab_group(ids[0], CloseTabs::Others, cx);
                assert_eq!(this.open_tabs, vec![ids[0]]);
                this.reopen_tab(cx);
                assert_eq!(this.open_tabs, vec![ids[0], ids[1]]);
                this.close_tab_group(ids[0], CloseTabs::All, cx);
                assert!(this.open_tabs.is_empty());
                this.reopen_tab(cx);
                assert_eq!(this.open_tabs, vec![ids[1]]);
                assert!(this.history.is_empty());
                this.open_tab_menu(this.active, w, cx);
                assert_eq!(this.overlay, Some(super::overlay::Overlay::TabMenu));
                this.close_overlay(w, cx);
                eprintln!("ACW_TAB_CLOSE_REOPEN_REORDER_OK");
            }),
            "tabisolation" => {
                assert!(self.closed_tabs.is_empty());
                assert!(self.open_tabs.is_empty());
                self.reopen_tab(cx);
                assert!(self.open_tabs.is_empty());
                eprintln!("ACW_CLOSED_TABS_PROJECT_ISOLATION_OK");
            }
            "formatseed" => {
                self.set_method(self.active, Method::Post, cx);
                self.set_request_tab(self.active, RequestTab::Body, cx);
                self.active_draft()
                    .body
                    .clone()
                    .update(cx, |f, cx| f.set_text(JSON, cx));
                self.format_request_body(cx);
            }
            "formatcheck" => {
                assert!(self.body_format.pending.is_none());
                let text = self.active_draft().body.read(cx).text();
                assert!(
                    text.contains('\n')
                        && text.contains("129.00")
                        && text.contains("fixture-format-secret")
                );
                assert!(self.history.is_empty());
                self.undo_body_format(cx);
                assert!(self.active_draft().body.read(cx).text() == JSON);
                eprintln!("ACW_JSON_FORMAT_UNDO_NO_SEND_OK");
            }
            "formatstale" => {
                self.active_draft()
                    .body
                    .clone()
                    .update(cx, |f, cx| f.set_text(JSON, cx));
                self.format_request_body(cx);
                self.active_draft()
                    .body
                    .clone()
                    .update(cx, |f, cx| f.set_text("newer edit", cx));
            }
            "formatstalecheck" => {
                assert!(self.body_format.pending.is_none());
                assert!(self.active_draft().body.read(cx).text() == "newer edit");
                eprintln!("ACW_JSON_STALE_RESULT_DISCARDED_OK");
            }
            "formatinvalid" => {
                self.active_draft()
                    .body
                    .clone()
                    .update(cx, |f, cx| f.set_text(r#"{"a":1,"a":2}"#, cx));
                self.format_request_body(cx);
            }
            "formatinvalidcheck" => {
                assert!(self.body_format.pending.is_none());
                assert!(self.active_draft().body.read(cx).text() == r#"{"a":1,"a":2}"#);
                assert!(self.history.is_empty());
                eprintln!("ACW_JSON_DUPLICATE_PRESERVED_OK");
            }
            "formattedget" => {
                assert!(self.body_format.pending.is_none());
                self.set_method(self.active, Method::Get, cx);
                self.set_request_tab(self.active, RequestTab::Body, cx);
                self.mark_dirty(cx);
            }
            "usabilityrestore" => {
                assert_eq!(self.matching_requests(cx).len(), 3);
                assert!(self.closed_tabs.is_empty());
                assert!(self.active_draft().body.read(cx).text().contains("129.00"));
                assert!(
                    !self
                        .active_draft()
                        .body
                        .read(cx)
                        .text()
                        .contains("fixture-format-secret")
                );
                assert!(self.history.is_empty());
                eprintln!("ACW_USABILITY_RESTART_REDACTION_OK");
            }
            _ => return false,
        }
        true
    }
}
