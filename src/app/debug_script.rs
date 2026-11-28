//! Debug builds only: runs scripted actions at startup so a UI state can be put on
//! screen and screenshotted without synthetic input. Set `ACW_DEBUG_SCRIPT` to a
//! `;`-separated list, for example `send;wait:900;rtab:timeline`.
//!
//! Steps: `send`, `open:<n>` (n-th seeded request), `rtab:<body|headers|timeline|tls>`,
//! `qtab:<params|headers|auth|body|curl>`, `lab`, `menu`, `toast:<text>`, `wait:<ms>`.

use std::time::Duration;

use gpui::{AppContext, Context};

use super::AcwApp;
use super::request::{RequestTab, ResponseTab};

impl AcwApp {
    pub(super) fn run_debug_script(&mut self, script: &str, cx: &mut Context<Self>) {
        let steps: Vec<String> = script
            .split(';')
            .map(str::trim)
            .filter(|step| !step.is_empty())
            .map(str::to_owned)
            .collect();

        let window = self.window;
        cx.spawn(async move |this, cx| {
            cx.update_window(window, |_, window, cx| {
                window.activate_window();
                cx.activate(true);
            })
            .ok();
            // Presentation probes activate this disposable process externally.
            // Wait for that handshake without blocking the native event loop.
            if let Some(path) = std::env::var_os("ACW_DEBUG_READY_FILE") {
                let began = std::time::Instant::now();
                loop {
                    let path = std::path::PathBuf::from(path.clone());
                    let ready = cx
                        .background_executor()
                        .spawn(async move { path.is_file() })
                        .await;
                    if ready {
                        break;
                    }
                    assert!(
                        began.elapsed() < Duration::from_secs(15),
                        "native probe activation timed out"
                    );
                    cx.background_executor()
                        .timer(Duration::from_millis(25))
                        .await;
                }
            }
            for step in steps {
                if let Some(kind) = step.strip_prefix("await:") {
                    eprintln!("ACW_AWAIT_{kind}");
                    let began = std::time::Instant::now();
                    loop {
                        let ready = this
                            .update(cx, |this, cx| {
                                if kind == "frames" {
                                    cx.notify();
                                }
                                match kind {
                                    "project" => {
                                        this.projects.active.is_some() && !this.projects.loading
                                    }
                                    "body" => {
                                        this.active_draft().in_flight.is_none()
                                            && this.active_draft().pending_run.is_none()
                                            && this.active_draft().shown_run.is_some()
                                    }
                                    "bodyview" => {
                                        this.projects.active.is_some()
                                            && !this.projects.overview
                                            && this.view == super::MainView::Requests
                                            && this.open_tabs.contains(&this.active)
                                            && !this.view_preferences.response_collapsed
                                            && this.active_draft().response_tab == ResponseTab::Body
                                            && this.active_draft().shown_body.is_some()
                                            && this.body_navigation.bounds.get().is_some_and(|b| {
                                                b.size.width > gpui::px(0.)
                                                    && b.size.height > gpui::px(0.)
                                            })
                                    }
                                    "frames" => this.large_probe.remaining == 0,
                                    "search" => this.find_open && !this.body_search.pending,
                                    _ => panic!("unknown await fixture"),
                                }
                            })
                            .unwrap_or(true);
                        if ready {
                            break;
                        }
                        if kind == "frames" {
                            let began_draw = std::time::Instant::now();
                            let cpu = super::debug_large_json::thread_time();
                            cx.update_window(window, |_, window, cx| {
                                window.draw(cx).clear();
                            })
                            .ok();
                            let elapsed = began_draw.elapsed().as_secs_f64() * 1000.;
                            let cpu = cpu
                                .zip(super::debug_large_json::thread_time())
                                .map(|(a, b)| b - a);
                            this.update(cx, |this, _| {
                                this.large_probe.draw_ms.push(elapsed);
                                if let Some(cpu) = cpu {
                                    this.large_probe.thread_ms.push(cpu);
                                }
                            })
                            .ok();
                        }
                        assert!(
                            began.elapsed() < Duration::from_secs(120),
                            "local fixture timed out"
                        );
                        cx.background_executor()
                            .timer(Duration::from_millis(if kind == "frames" { 8 } else { 25 }))
                            .await;
                    }
                } else if let Some(spec) = step.strip_prefix("longtext:") {
                    super::debug_text_perf::run(&this, spec, window, cx).await;
                } else if step == "fontmodelcheck" {
                    super::debug_font_query::run(&this, window, cx).await;
                } else if step == "scrollmodelcheck" {
                    super::debug_scroll_trace::model_check(&this, window, cx).await;
                } else if let Some(spec) = step.strip_prefix("scrolltrace:") {
                    super::debug_scroll_trace::run(spec, window, cx).await;
                } else if let Some(spec) = step.strip_prefix("auditwheel:") {
                    super::debug_scroll_audit::wheel(spec, window, cx).await;
                } else if let Some(millis) = step.strip_prefix("wait:") {
                    let millis = millis.parse().unwrap_or(0);
                    cx.background_executor()
                        .timer(Duration::from_millis(millis))
                        .await;
                } else {
                    this.update(cx, |this, cx| this.debug_step(&step, cx)).ok();
                }
                if std::env::var_os("ACW_DEBUG_NATIVE_FRAMES").is_some() {
                    // Publish programmatic fixture edits through a platform frame.
                    // Do not consume/clear its scene before the GPU can present it.
                    cx.update_window(window, |_, window, _| window.refresh())
                        .ok();
                    cx.background_executor()
                        .timer(Duration::from_millis(50))
                        .await;
                } else {
                    // Explicit scene construction makes controller/render checks independent
                    // of macOS occlusion throttling. It does not measure GPU presentation.
                    cx.update_window(window, |_, window, cx| {
                        window.refresh();
                        window.draw(cx).clear();
                    })
                    .ok();
                }
            }
        })
        .detach();
    }

    fn debug_step(&mut self, step: &str, cx: &mut Context<Self>) {
        let (name, argument) = step.split_once(':').unwrap_or((step, ""));
        if self.debug_body_step(name, argument, cx) {
            return;
        }
        if self.trace_setup(name, cx) {
            return;
        }
        if self.debug_scroll_extras(name, argument, cx) {
            return;
        }
        if self.debug_scroll_step(name, argument, cx) {
            return;
        }
        if self.debug_large_step(name, argument, cx) {
            return;
        }
        if self.debug_navigation_step(name, cx) {
            return;
        }
        if self.debug_scoped_auth_step(name, argument, cx) {
            return;
        }
        if self.debug_flow_ui_step(name, cx) {
            return;
        }
        if self.debug_redirect_step(name, argument, cx) {
            return;
        }
        if self.debug_removal_step(name, cx) {
            return;
        }
        if self.debug_chrome_step(name, cx) {
            return;
        }
        if self.debug_usability_step(name, argument, cx) {
            return;
        }
        if self.debug_comfort_step(name, argument, cx) {
            return;
        }
        if self.debug_project_step(name, argument, cx) {
            return;
        }
        if self.debug_ui_step(name, cx) {
            return;
        }
        if self.debug_collection_step(name, cx) {
            return;
        }
        if self.debug_organization_step(name, cx) {
            return;
        }
        if self.debug_environment_step(name, argument, cx) {
            return;
        }
        if self.debug_response_step(name, argument, cx) {
            return;
        }
        let active = self.active;
        match name {
            "startupcheck" => {
                assert!(self.projects.active.is_none());
                assert!(self.open_tabs.is_empty());
                assert!(self.active_draft().url.read(cx).text().is_empty());
                eprintln!("ACW_STARTUP_FLAVOR_OK");
            }
            "import" => {
                let text = argument.to_owned();
                self.with_window(cx, move |this, window, cx| {
                    this.open_curl_import(window, cx);
                    this.curl_import
                        .field
                        .update(cx, |field, cx| field.set_text(&text, cx));
                    this.preview_curl_import(cx);
                });
            }
            "importreplace" => {
                self.curl_import
                    .field
                    .update(cx, |field, cx| field.set_text(argument, cx));
                self.preview_curl_import(cx);
            }
            "importassert" => match argument {
                "ready" => assert!(self.curl_import.ready(), "import preview should be ready"),
                "error" => assert!(
                    matches!(self.curl_import.preview, Some(Err(_))),
                    "invalid import should be reported"
                ),
                "empty" => assert!(
                    self.curl_import.field.read(cx).text().is_empty()
                        && self.curl_import.preview.is_none()
                        && !self.curl_import.pending,
                    "transient command should be cleared"
                ),
                "nosend" => assert!(
                    self.history.is_empty() && self.requests.iter().all(|r| r.in_flight.is_none()),
                    "import must not send"
                ),
                _ => panic!("unknown import assertion"),
            },
            "importapply" => self.with_window(cx, |this, window, cx| {
                let imported = this
                    .curl_import
                    .preview
                    .as_ref()
                    .and_then(|p| p.as_ref().ok())
                    .expect("ready preview");
                let expected = imported.request.clone();
                let follow = imported.follow_redirects;
                let before = this.requests.len();
                let runs = this.history.len();
                this.apply_curl_import(window, cx);
                assert_eq!(this.requests.len(), before + 1, "one new request");
                assert!(
                    this.build_request_spec(this.active, cx)
                        .is_ok_and(|s| s == expected),
                    "draft must preserve imported request"
                );
                assert_eq!(this.active_draft().follow_redirects, follow);
                assert!(this.overlay.is_none() && this.active_draft().in_flight.is_none());
                assert_eq!(this.history.len(), runs, "import must not send");
                assert!(this.curl_import.field.read(cx).text().is_empty());
                eprintln!("ACW_IMPORT_UI_CHECK_OK");
            }),
            "importcancel" => self.with_window(cx, |this, window, cx| {
                let before = this.requests.len();
                this.close_overlay(window, cx);
                assert_eq!(
                    this.requests.len(),
                    before,
                    "cancel must not create a draft"
                );
                assert!(this.curl_import.field.read(cx).text().is_empty());
                eprintln!("ACW_IMPORT_CANCEL_CHECK_OK");
            }),
            "assertresponse" => {
                let run = self.history.newest_for(self.active).expect("completed run");
                assert!(
                    matches!(&run.run.outcome, acw::domain::RunOutcome::Completed(r) if r.status.to_string() == argument),
                    "expected response status"
                );
                eprintln!("ACW_RESPONSE_CHECK_OK");
            }
            "assertpresented" => {
                let draft = self.active_draft();
                assert!(draft.pending_run.is_none() && draft.presentation_task.is_none());
                assert!(draft.shown_body.is_some());
                assert_eq!(
                    draft.shown_run,
                    self.history.newest_for(self.active).map(|e| e.number)
                );
                eprintln!("ACW_PRESENTATION_CHECK_OK");
            }
            "previousrun" => self.step_run(true, cx),
            "nextrun" => self.step_run(false, cx),
            "historybudget" => {
                assert!(self.history.is_empty(), "set fixture budget before sending");
                self.history = acw::domain::RunHistory::with_body_budget(
                    argument.parse().expect("byte budget"),
                );
            }
            "asserthistory" => {
                assert_eq!(
                    self.history.len(),
                    argument.parse::<usize>().expect("history count")
                );
                assert!(
                    self.redirected_from.iter().all(|(child, parent)| self
                        .history
                        .get(*child)
                        .is_some()
                        && self.history.get(*parent).is_some())
                );
                eprintln!("ACW_HISTORY_BUDGET_CHECK_OK");
            }
            "quit" => self.request_quit(cx),
            "send" => self.send_active(cx),
            "hop" => self.follow_redirect(cx),
            "vim" => self.toggle_vim(cx),
            "down" => self.move_cursor(argument.parse().unwrap_or(1), cx),
            "find" => {
                let text = argument.to_owned();
                self.with_window(cx, move |this, window, cx| {
                    this.open_find(window, cx);
                    this.find_field
                        .update(cx, |field, cx| field.set_text(&text, cx));
                    this.find_restart(cx);
                });
            }
            "findnext" => self.step_find(true, cx),
            "method" => {
                if let Some(method) = acw::domain::Method::parse(argument) {
                    self.set_method(active, method, cx);
                }
            }
            "togglefollow" => self.toggle_follow_redirects(active, cx),
            "toggleverify" => self.toggle_verify_tls(active, cx),
            "palette" => self.with_window(cx, |this, window, cx| this.open_palette(window, cx)),
            "palettetype" => {
                let text = argument.to_owned();
                self.palette_query
                    .update(cx, |field, cx| field.set_text(&text, cx));
                self.palette_selected = 0;
                cx.notify();
            }
            "settings" => self.with_window(cx, |this, window, cx| this.open_settings(window, cx)),
            "capture" => self.open_capture(cx),
            "capstart" => self.start_capture(cx),
            "capselect" => {
                // Select the newest capture, then optionally switch to its response.
                if let Some(id) = self.capture.entries.last().map(|entry| entry.id()) {
                    self.select_capture(id, cx);
                }
                if argument == "response" {
                    self.set_capture_tab(super::capture::CaptureTab::Response, cx);
                }
            }
            "capreveal" => self.toggle_capture_reveal(cx),
            "authkind" => self.set_auth_kind(active, acw::domain::AuthKind::from_key(argument), cx),
            "authuser" | "authpass" | "authtoken" => {
                if let Some(draft) = self.draft(active) {
                    let field = match name {
                        "authuser" => draft.auth.username.clone(),
                        "authpass" => draft.auth.password.clone(),
                        _ => draft.auth.token.clone(),
                    };
                    let text = argument.to_owned();
                    field.update(cx, |field, cx| field.set_text(&text, cx));
                }
            }
            "reveal" => self.toggle_auth_reveal(active, cx),
            "follow" => {
                if let Some(draft) = self.draft_mut(active) {
                    draft.follow_redirects = true;
                }
            }
            #[cfg(feature = "dev-lab")]
            "lab" => self.run_lab(cx),
            "menu" => {
                self.method_menu_open = true;
                cx.notify();
            }
            "toast" => self.show_toast(argument.to_owned(), cx),
            "open" => {
                let id = argument
                    .parse::<usize>()
                    .ok()
                    .and_then(|index| self.requests.get(index))
                    .map(|draft| draft.id);
                if let Some(id) = id {
                    self.open_request(id, cx);
                }
            }
            "rtab" => {
                let tab = match argument {
                    "headers" => ResponseTab::Headers,
                    "timeline" => ResponseTab::Timeline,
                    "redirects" => ResponseTab::Redirects,
                    "tls" => ResponseTab::Tls,
                    "connection" => ResponseTab::Connection,
                    _ => ResponseTab::Body,
                };
                self.set_response_tab(active, tab, cx);
            }
            "qtab" => {
                let tab = match argument {
                    "headers" => RequestTab::Headers,
                    "auth" => RequestTab::Auth,
                    "settings" => RequestTab::Settings,
                    "body" => RequestTab::Body,
                    "curl" => RequestTab::Curl,
                    _ => RequestTab::Params,
                };
                self.set_request_tab(active, tab, cx);
            }
            _ => {}
        }
    }
}
