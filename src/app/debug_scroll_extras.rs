//! Focus retention and less common surfaces for the explicit scroll audit.
use super::{
    AcwApp,
    organization::{OrganizationMode, Target},
    request::RowKind,
    scoped_auth::AuthTarget,
};
use crate::ui::scroll_audit as audit;
use gpui::Context;
impl AcwApp {
    pub(super) fn debug_scroll_extras(
        &mut self,
        name: &str,
        arg: &str,
        cx: &mut Context<Self>,
    ) -> bool {
        match name {
            "auditflowreturn" => {
                self.close_flow_details(cx);
                assert!(self.flow_view.selected.is_none());
                eprintln!("ACW_SCROLL_FLOW_RETURN_OK");
            }
            "auditsingleline" => {
                self.lists.reveal("request-params", 0);
                let value = self.active_draft().params[0].value.clone();
                value.update(cx, |f, cx| f.set_text(&"fixture ".repeat(80), cx));
                audit::watch_field(value.entity_id(), "nested-value");
            }
            "auditnestedcheck" => {
                let child = audit::snapshot("nested-value").unwrap();
                let parent = audit::snapshot("request-params").unwrap();
                assert!(child.max.width > gpui::px(100.));
                assert!(
                    (child.offset.x - child.max.width).abs() < gpui::px(1.),
                    "vertical jitter scrolled a single-line field"
                );
                assert!(
                    (parent.offset.y + gpui::px(12.5)).abs() < gpui::px(1.),
                    "vertical gesture did not reach the table"
                );
                eprintln!("ACW_SCROLL_DIAGONAL_PARENT_OK");
            }
            "tinywindow" => self.with_window(cx, |_, w, _| {
                w.resize(gpui::size(gpui::px(900.), gpui::px(600.)))
            }),
            "auditreveal" => {
                let child = audit::snapshot(arg).expect("child scroll region");
                let parent = audit::snapshot("flow-detail-content").unwrap();
                audit::nudge(
                    "flow-detail-content",
                    gpui::point(
                        gpui::px(0.),
                        parent.bounds.center().y - child.bounds.center().y,
                    ),
                );
            }
            "auditbottom" => {
                audit::nudge(arg, gpui::point(gpui::px(0.), gpui::px(-1_000_000.)));
            }
            "audittop" => {
                audit::nudge(arg, gpui::point(gpui::px(0.), gpui::px(1_000_000.)));
            }
            "auditresize" => self.set_region_value(
                match arg {
                    "sidebar" => acw::domain::layout::ResizeRegion::Sidebar,
                    "capture" if self.capture_stacked() => {
                        acw::domain::layout::ResizeRegion::CaptureHeight
                    }
                    "capture" => acw::domain::layout::ResizeRegion::CaptureWidth,
                    _ => acw::domain::layout::ResizeRegion::RequestWidth,
                },
                if arg == "request" {
                    if self.view_preferences.request_width > 500. {
                        420.
                    } else {
                        560.
                    }
                } else {
                    320.
                },
            ),
            "auditfocus" => self.with_window(cx, |this, w, cx| {
                // Match a user focusing a visible row before scrolling it away.
                this.lists.reveal("request-params", 0);
                this.active_draft().params[0].key.read(cx).focus(w)
            }),
            "auditfocuscheck" => {
                let before = arg == "before";
                self.with_window(cx, move |this, w, cx| {
                    let row = &this.active_draft().params[0];
                    assert!(
                        row.key.read(cx).is_focused(w),
                        "offscreen editor lost focus"
                    );
                    assert!(
                        row.focus.contains_focused(w, cx),
                        "focused row left the native focus tree"
                    );
                    if !before {
                        assert!(audit::snapshot("request-params").unwrap().bottom > 2);
                    }
                    eprintln!("ACW_SCROLL_FOCUS_RETAINED");
                });
            }
            "auditaddrow" => self.with_window(cx, |this, w, cx| {
                this.add_row(this.active, RowKind::Param, w, cx)
            }),
            "auditaddcheck" => self.with_window(cx, |this, w, cx| {
                let row = this.active_draft().params.last().unwrap();
                assert!(row.key.read(cx).is_focused(w));
                let s = audit::snapshot("request-params").unwrap();
                assert_eq!(s.bottom, s.items - 1, "new row/add control not revealed");
                eprintln!("ACW_SCROLL_ADD_REVEALED");
            }),
            "auditoverlay" => {
                let arg = arg.to_owned();
                self.with_window(cx, move |this, w, cx| {
                    if !arg.starts_with("scope-") {
                        this.close_overlay(w, cx);
                    }
                    match arg.as_str() {
                        "palette" => this.open_palette(w, cx),
                        "move" => {
                            let root = this.active_draft().folder.clone();
                            for i in 0..80 {
                                this.folders.push(acw::domain::organization::Folder {
                                    id: format!("fixture-folder-{i}"),
                                    name: format!("Fixture folder {i}"),
                                    parent: root.clone(),
                                });
                            }
                            this.organize(
                                OrganizationMode::Move(Target::Request(this.active)),
                                w,
                                cx,
                            );
                        }
                        "import" => {
                            this.open_curl_import(w, cx);
                            this.curl_import.field.update(cx, |f, cx| {
                                f.set_text(
                                    &format!("curl http://127.0.0.1/{}", "fixture/".repeat(300)),
                                    cx,
                                )
                            });
                            audit::watch_field(this.curl_import.field.entity_id(), "import-field");
                            this.preview_curl_import(cx);
                        }
                        "scope-basic" => this.choose_auth(
                            AuthTarget::Scope,
                            Some(acw::domain::AuthKind::Basic),
                            cx,
                        ),
                        "scope-bearer" => this.choose_auth(
                            AuthTarget::Scope,
                            Some(acw::domain::AuthKind::Bearer),
                            cx,
                        ),
                        "scope-apikey" => this.choose_auth(
                            AuthTarget::Scope,
                            Some(acw::domain::AuthKind::ApiKey),
                            cx,
                        ),
                        _ => panic!("unknown audit overlay"),
                    }
                });
            }
            _ => return false,
        }
        cx.notify();
        true
    }
}
