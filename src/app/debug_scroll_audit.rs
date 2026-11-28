//! Native scroll-controller/scene checks; no OS input, user data, or real traffic.
use super::{
    AcwApp, MainView,
    request::{RequestTab, ResponseTab},
};
use crate::ui::scroll_audit as audit;
use acw::domain::AuthKind;
use gpui::{
    AnyWindowHandle, App, AppContext, AsyncApp, Context, ScrollDelta, ScrollWheelEvent, TouchPhase,
    Window, point, px,
};
use std::time::Instant;
impl AcwApp {
    pub(super) fn debug_scroll_step(
        &mut self,
        name: &str,
        arg: &str,
        cx: &mut Context<Self>,
    ) -> bool {
        match name {
            "auditseed" => {
                self.seed_scroll_audit(cx);
            }
            "auditview" => {
                self.with_window(cx, {
                    let arg = arg.to_owned();
                    move |this, w, cx| {
                        this.close_overlay(w, cx);
                        this.projects.overview = false;
                        this.view = MainView::Requests;
                        match arg.as_str() {
                            "params" => {
                                this.draft_mut(this.active).unwrap().request_tab =
                                    RequestTab::Params
                            }
                            "headers" => {
                                this.draft_mut(this.active).unwrap().request_tab =
                                    RequestTab::Headers
                            }
                            "auth" => {
                                this.set_auth_kind(this.active, AuthKind::Basic, cx);
                                this.draft_mut(this.active).unwrap().request_tab = RequestTab::Auth;
                            }
                            "body" => {
                                this.draft_mut(this.active).unwrap().request_tab = RequestTab::Body
                            }
                            "curl" => {
                                this.draft_mut(this.active).unwrap().request_tab = RequestTab::Curl
                            }
                            "options" => {
                                this.draft_mut(this.active).unwrap().request_tab =
                                    RequestTab::Settings
                            }
                            "response-body" => {
                                this.draft_mut(this.active).unwrap().response_tab =
                                    ResponseTab::Body
                            }
                            "response-headers" => {
                                this.draft_mut(this.active).unwrap().response_tab =
                                    ResponseTab::Headers
                            }
                            "timeline" => {
                                this.draft_mut(this.active).unwrap().response_tab =
                                    ResponseTab::Timeline
                            }
                            "tls" => {
                                this.draft_mut(this.active).unwrap().response_tab = ResponseTab::Tls
                            }
                            "connection" => {
                                this.draft_mut(this.active).unwrap().response_tab =
                                    ResponseTab::Connection
                            }
                            "capture-request" => {
                                this.view = MainView::Capture;
                                this.capture.tab = super::capture::CaptureTab::Request;
                            }
                            "capture-response" => {
                                this.view = MainView::Capture;
                                this.capture.tab = super::capture::CaptureTab::Response;
                            }
                            "overview" => {
                                this.projects.overview = true;
                            }
                            "picker" => {
                                this.projects.active = None;
                            }
                            "general" | "appearance" | "network" | "about" => {
                                this.open_settings(w, cx);
                                this.settings_section = match arg.as_str() {
                                    "appearance" => {
                                        super::app_settings::SettingsSection::Appearance
                                    }
                                    "network" => super::app_settings::SettingsSection::Network,
                                    "about" => super::app_settings::SettingsSection::About,
                                    _ => super::app_settings::SettingsSection::General,
                                };
                            }
                            "font-picker" => {
                                this.open_font_picker(super::appearance::FontTarget::Editor, w, cx)
                            }
                            "environments" => {
                                this.open_environments(w, cx);
                                this.select_environment(Some(0), cx);
                            }
                            "environment-picker" => this.open_environment_picker(w, cx),
                            "project-settings" => this.open_scope_settings(
                                super::scoped_auth::ScopeTarget::Project,
                                w,
                                cx,
                            ),
                            "collection-settings" => this.open_scope_settings(
                                super::scoped_auth::ScopeTarget::Collection(
                                    this.active_draft().folder.clone().unwrap(),
                                ),
                                w,
                                cx,
                            ),
                            _ => panic!("unknown audit surface"),
                        }
                        cx.notify();
                    }
                });
            }
            "auditfont" => {
                self.set_font_size(super::appearance::FontTarget::Interface, 18., cx);
                self.set_font_size(super::appearance::FontTarget::Editor, 22., cx);
            }
            "auditcase" => eprintln!("ACW_SCROLL_CASE {arg}"),
            "auditdump" => {
                for (k, s) in audit::all() {
                    eprintln!(
                        "ACW_SCROLL_BOUNDS key={k} viewport={:?} max={:?} offset={:?} bottom={}",
                        s.bounds, s.max, s.offset, s.items
                    );
                }
            }
            _ => return false,
        }
        cx.notify();
        true
    }
}
const SCENE_INPUT: &str = "controller";
fn dispatch_wheel(
    w: &mut Window,
    key: &str,
    dx: f32,
    dy: f32,
    at: gpui::Point<gpui::Pixels>,
    cx: &mut App,
) {
    if key == "request-body" {
        let app = w.root::<AcwApp>().unwrap().unwrap();
        app.update(cx, |this, cx| {
            this.active_draft().body.update(cx, |field, cx| {
                field.audit_scroll(
                    &ScrollWheelEvent {
                        position: at,
                        delta: ScrollDelta::Pixels(point(px(dx), px(dy))),
                        touch_phase: TouchPhase::Moved,
                        ..Default::default()
                    },
                    w,
                    cx,
                )
            })
        });
    } else {
        audit::nudge(key, point(px(dx), px(dy)));
    }
}
pub(super) async fn wheel(arg: &str, window: AnyWindowHandle, cx: &mut AsyncApp) {
    let parts = arg.split(',').collect::<Vec<_>>();
    let key = parts[0];
    let dx = parts.get(1).unwrap_or(&"0").parse::<f32>().unwrap();
    let dy = parts.get(2).unwrap_or(&"-12.5").parse::<f32>().unwrap();
    let count = parts.get(3).unwrap_or(&"8").parse::<usize>().unwrap();
    let s = audit::snapshot(key).unwrap_or_else(|| panic!("audit region not rendered: {key}"));
    assert!(
        s.bounds.size.width > px(0.) && s.bounds.size.height > px(0.),
        "empty scroll viewport: {key}"
    );
    let before = audit::all();
    let mut times = vec![];
    let mut event_times = vec![];
    for _ in 0..count {
        let event_started = Instant::now();
        let target = if matches!(key, "flow-detail-url" | "flow-detail-next-url") {
            s.bounds
                .intersect(&audit::snapshot("flow-detail-content").unwrap().bounds)
        } else {
            s.bounds
        };
        assert!(
            target.size.width > px(0.) && target.size.height > px(0.),
            "scroll target must be visible"
        );
        let at = target.center();
        cx.update_window(window, |_, w, cx| dispatch_wheel(w, key, dx, dy, at, cx))
            .unwrap();
        // update_window completes the App update and flushes model effects.
        // Stay synchronous until draw so a platform frame cannot consume the
        // invalidation first and make this explicit CPU sample look cheaper.
        let t = Instant::now();
        cx.update_window(window, |_, w, cx| {
            if SCENE_INPUT == "controller" {
                w.refresh();
            }
            w.draw(cx).clear();
        })
        .unwrap();
        times.push(t.elapsed().as_secs_f64() * 1000.);
        event_times.push(event_started.elapsed().as_secs_f64() * 1000.);
    }
    let end = audit::snapshot(key).unwrap();
    times.sort_by(f64::total_cmp);
    event_times.sort_by(f64::total_cmp);
    eprintln!(
        "ACW_SCROLL_EVIDENCE {}",
        serde_json::json!({"key":key,"source_range":if key=="request-tabs" {audit::tab_range()} else {None},"input":SCENE_INPUT,"forced_refresh":SCENE_INPUT == "controller","delta":[dx,dy],"samples":count,"before":[s.offset.x.to_f64(),s.offset.y.to_f64()],"after":[end.offset.x.to_f64(),end.offset.y.to_f64()],"max":[end.max.width.to_f64(),end.max.height.to_f64()],"viewport":[end.bounds.size.width.to_f64(),end.bounds.size.height.to_f64()],"children":end.items,"bottom":end.bottom,"first_height":end.first_height,"event_scene_p95_ms":event_times[((event_times.len() as f64*0.95).ceil() as usize).saturating_sub(1)],"scene_p50_ms":times[times.len()/2],"scene_p95_ms":times[((times.len() as f64*0.95).ceil() as usize).saturating_sub(1)]})
    );
    for (other, old) in before {
        if other != key {
            if let Some(new) = audit::snapshot(&other) {
                if old.offset != new.offset {
                    eprintln!(
                        "ACW_SCROLL_OTHER_MOVED target={key} other={other} before={:?} after={:?}",
                        old.offset, new.offset
                    );
                }
            }
        }
    }
}
