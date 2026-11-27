//! Native controller checks for Flow virtualization and stable selection/scrolling.
use super::{
    AcwApp,
    request::{RequestTab, ResponseTab},
};
use acw::domain::{
    ConnectionInfo, Header, RequestRun, RequestSpec, ResponseSnapshot, RunOutcome, Timings,
};
use gpui::{Context, ScrollStrategy};
use std::time::Duration;
impl AcwApp {
    pub(super) fn debug_flow_ui_step(&mut self, name: &str, cx: &mut Context<Self>) -> bool {
        match name {
            "flowlong" | "flowshort" => {
                let short = name == "flowshort";
                self.with_window(cx, move |this, w, cx| {
                    this.new_request(w, cx);
                    let id = this.active;
                    let mut prefix = None;
                    let mut last = 0;
                    let count = if short { 4 } else { 64 };
                    for i in 0..count {
                        let path = if short {
                            format!("http://127.0.0.1/hop/{i}")
                        } else {
                            format!("http://127.0.0.1/hop/{i}/{}", "fixture/".repeat(60))
                        };
                        let mut request = RequestSpec::get(url::Url::parse(&path).unwrap());
                        request.method = match i % 3 {
                            0 => acw::domain::Method::Options,
                            1 => acw::domain::Method::Delete,
                            _ => acw::domain::Method::Get,
                        };
                        let run = RequestRun {
                            request,
                            timings: Timings {
                                tcp: Some(Duration::from_millis(1)),
                                time_to_headers: Duration::from_millis(3),
                                total: Duration::from_millis(4),
                                ..Default::default()
                            },
                            connection: ConnectionInfo::default(),
                            outcome: RunOutcome::Completed(ResponseSnapshot {
                                status: if i == count - 1 { 200 } else { 302 },
                                http_version: "HTTP/1.1".into(),
                                headers: if i == count - 1 {
                                    vec![]
                                } else {
                                    vec![Header {
                                        name: "Location".into(),
                                        value: if short {
                                            format!("/hop/{}", i + 1)
                                        } else {
                                            format!("/hop/{}/{}", i + 1, "fixture/".repeat(60))
                                        },
                                    }]
                                },
                                body: vec![],
                                decoded: None,
                                decoding_error: None,
                            }),
                        };
                        last = this.history.push_with_flow(id, run, prefix);
                        prefix = this.history.flow(last).cloned();
                    }
                    this.show_run(id, last, cx);
                    this.set_response_tab(id, ResponseTab::Redirects, cx);
                });
            }
            "flowend" => {
                self.flow_view
                    .scroll
                    .scroll_to_item_strict(63, ScrollStrategy::Bottom);
                cx.notify();
            }
            "flowtop" => {
                self.flow_view
                    .scroll
                    .scroll_to_item_strict(0, ScrollStrategy::Top);
                cx.notify();
            }
            "flowvirtualcheck" => {
                assert_eq!(self.flow_view.rows.len(), 64);
                let (start, end) = self.flow_view.last_range.expect("list rendered");
                assert!(
                    end - start < 64 && end > start,
                    "offscreen rows must not render"
                );
                assert_eq!(
                    self.flow_view.prepared_count, 1,
                    "scrolling must reuse prepared previews"
                );
                assert!(
                    self.flow_view
                        .rows
                        .iter()
                        .all(|r| r.preview.chars().count() <= 160)
                );
                eprintln!("ACW_FLOW_VISIBLE_ROWS_AND_CACHE_OK_{start}_{end}");
            }
            "flowwidthcheck" => {
                let layout = self.flow_view.layout.borrow();
                let gap = layout.list_right - layout.timing_right;
                assert!(
                    (15. ..70.).contains(&gap),
                    "timing must sit at the pane's right edge; gap was {gap}"
                );
                eprintln!("ACW_FLOW_RIGHT_ALIGNED_TIMING_OK");
            }
            "flowendcheck" => {
                let (start, end) = self.flow_view.last_range.unwrap();
                assert!(start > 0 && end == 64);
                assert!(self.flow_view.scroll.0.borrow().base_handle.offset().y < gpui::px(0.));
                eprintln!("ACW_FLOW_SCROLL_REACHES_LAST_HOP_OK");
            }
            "flowexpiredselect" => {
                let anchor = self.flow_view.anchor.unwrap();
                let first = self.flow_view.rows[0].step.number;
                assert!(self.history.get(first).is_none());
                let offset = self.flow_view.scroll.0.borrow().base_handle.offset();
                self.select_flow_step(anchor, first, cx);
                assert_eq!(self.active_draft().response_tab, ResponseTab::Redirects);
                assert_eq!(
                    self.flow_view.scroll.0.borrow().base_handle.offset(),
                    offset
                );
                assert_eq!(self.flow_view.selected, Some(first));
                assert!(!self.history.flow(anchor).unwrap().hops[0].phases.is_empty());
                self.inspect_redirect_hop(anchor, first, cx);
                assert_eq!(self.active_draft().response_tab, ResponseTab::Redirects);
                eprintln!("ACW_FLOW_EXPIRED_HOP_DETAILS_NO_SEND_OK");
            }
            "flowclosecheck" => {
                self.close_flow_details(cx);
                assert!(self.flow_view.selected.is_none());
                assert_eq!(self.flow_view.prepared_count, 1);
            }
            "flowlargefonts" => {
                self.set_font_size(super::appearance::FontTarget::Interface, 20., cx);
                self.set_font_size(super::appearance::FontTarget::Editor, 22., cx);
            }
            "flowretainedselect" => {
                let anchor = self.flow_view.anchor.unwrap();
                let last = self.flow_view.rows.last().unwrap().step.number;
                assert!(self.history.get(last).is_some());
                self.select_flow_step(anchor, last, cx);
            }
            "flowopenretained" => {
                let anchor = self.flow_view.anchor.unwrap();
                let step = self.flow_view.selected.unwrap();
                let before = self.history.len();
                self.inspect_redirect_hop(anchor, step, cx);
                assert_eq!(self.history.len(), before);
                assert!(self.active_draft().in_flight.is_none());
                assert_eq!(self.active_draft().response_tab, ResponseTab::Body);
            }
            "flowback" => self.set_response_tab(self.active, ResponseTab::Redirects, cx),
            "flowemptycache" => {
                assert!(self.flow_view.rows.is_empty() && self.flow_view.anchor.is_none());
                eprintln!("ACW_FLOW_PROJECT_CACHE_ISOLATION_OK");
            }
            "flowsettingscheck" => {
                let count = self.history.len();
                self.set_request_tab(self.active, RequestTab::Settings, cx);
                self.toggle_follow_redirects(self.active, cx);
                assert!(self.active_draft().follow_redirects);
                assert_eq!(self.history.len(), count);
                assert!(self.active_draft().in_flight.is_none());
                let tabs = ResponseTab::ALL;
                let connection = tabs
                    .iter()
                    .position(|t| *t == ResponseTab::Connection)
                    .unwrap();
                assert_eq!(tabs[connection + 1], ResponseTab::Redirects);
                assert_eq!(ResponseTab::Redirects.label(), "Flow");
                assert_eq!(RequestTab::Settings.label(), "Settings");
                self.set_region_value(acw::domain::layout::ResizeRegion::FlowDetails, 240.);
                self.mark_dirty(cx);
                eprintln!("ACW_FLOW_PLACEMENT_SETTINGS_AND_RESIZE_OK");
            }
            "flowuiprefs" => {
                assert_eq!(self.view_preferences.flow_detail_height, 240.);
                eprintln!("ACW_FLOW_INSPECTOR_SIZE_RESTART_OK");
            }
            _ => return false,
        }
        true
    }
}
