//! Debug-only, local large-response correctness and frame-scheduling observations.
use super::{
    AcwApp,
    request::{BodyViewMode, ResponseTab},
};
use acw::{
    domain::{RunError, RunOutcome},
    format::{BodyKind, MAX_ROW_BYTES},
};
use gpui::{Context, Window, point, px};
use std::time::Instant;
#[derive(Default)]
pub(super) struct LargeProbe {
    pub remaining: usize,
    pub draw_ms: Vec<f64>,
    pub thread_ms: Vec<f64>,
    last: Option<Instant>,
    intervals: Vec<f64>,
}
impl AcwApp {
    pub(super) fn debug_large_frame(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let probe = &mut self.large_probe;
        if probe.remaining == 0 {
            return;
        }
        let now = Instant::now();
        if let Some(last) = probe.last {
            probe.intervals.push((now - last).as_secs_f64() * 1000.);
        }
        probe.last = Some(now);
        probe.remaining -= 1;
        let handle = self.body_scroll.0.borrow().base_handle.clone();
        let offset = handle.offset();
        handle.set_offset(point(offset.x, offset.y - px(7.25)));
        let view = cx.entity().downgrade();
        window.on_next_frame(move |_, cx| {
            view.update(cx, |_, cx| cx.notify()).ok();
        });
    }
    pub(super) fn debug_large_step(
        &mut self,
        name: &str,
        arg: &str,
        cx: &mut Context<Self>,
    ) -> bool {
        match name {
            "largeprepare" => {
                let url = arg.to_owned();
                assert_eq!(url::Url::parse(&url).unwrap().host_str(), Some("127.0.0.1"));
                self.with_window(cx, move |this, w, cx| {
                    assert!(this.projects.active.is_some() && !this.projects.loading);
                    this.new_request(w, cx);
                    this.active_draft()
                        .url
                        .update(cx, |f, cx| f.set_text(&url, cx));
                    this.send_active(cx);
                });
            }
            "largecheck" => {
                let expected: usize = arg.parse().unwrap();
                let draft = self.active_draft();
                assert!(draft.pending_run.is_none() && draft.in_flight.is_none());
                let body = draft.shown_body.as_ref().expect("prepared document");
                assert_eq!(body.kind, BodyKind::Json);
                assert_eq!(body.hidden_bytes, 0);
                let indexed = body.indexed.as_ref().unwrap();
                assert_eq!(indexed.bytes().len(), expected);
                assert!(indexed.index.index_bytes() < 64 * 1024 * 1024);
                let entry = self.history.get(draft.shown_run.unwrap()).unwrap();
                let RunOutcome::Completed(response) = &entry.run.outcome else {
                    panic!("loopback response failed")
                };
                let original = if draft.shown_body_view == BodyViewMode::Raw {
                    &response.body
                } else {
                    response.display_body()
                };
                assert_eq!(
                    indexed.bytes().as_ptr(),
                    original.as_ptr(),
                    "viewer must share payload storage"
                );
                let rows = body.rows(body.row_count().saturating_sub(4)..body.row_count());
                assert!(!rows.is_empty() && rows.iter().all(|r| r.text.len() <= MAX_ROW_BYTES));
                assert!(self.body_navigation.rows.len() <= acw::domain::layout::SCROLL_WINDOW_ROWS);
                eprintln!(
                    "ACW_NATIVE_LARGE_JSON_OK bytes={} rows={} index_bytes={} mode={:?}",
                    expected,
                    body.row_count(),
                    indexed.index.index_bytes(),
                    draft.shown_body_view
                );
                eprintln!(
                    "ACW_GLYPH_WINDOW advance={:?} width={:?} viewport={:?}",
                    self.body_navigation.glyph_width,
                    self.body_navigation.width,
                    self.body_navigation.bounds.get().map(|b| b.size)
                );
            }
            "largebottom" => self.cursor_to_end(cx),
            "largebottomcheck" => {
                let count = self.active_draft().shown_body.as_ref().unwrap().row_count();
                let metrics = self.body_navigation.metrics.borrow();
                assert_eq!(metrics.last_range.end, count);
                if count > acw::domain::layout::SCROLL_WINDOW_ROWS {
                    assert!(self.body_navigation.rows.start > 0);
                } else {
                    assert_eq!(self.body_navigation.rows.start, 0);
                }
                assert!(metrics.max_rows < 256);
                eprintln!("ACW_LARGE_CONTINUOUS_LAST_ROW_OK");
            }
            "largemiddle" => {
                let count = self.active_draft().shown_body.as_ref().unwrap().row_count();
                self.cursor_to(count / 2, cx);
            }
            "largescroll" => {
                self.large_probe = LargeProbe {
                    remaining: 180,
                    ..Default::default()
                };
                let mut metrics = self.body_navigation.metrics.borrow_mut();
                metrics.samples.clear();
                metrics.kinds = 0;
                drop(metrics);
                self.with_window(cx, |_, window, cx| {
                    window.activate_window();
                    cx.activate(true);
                    cx.refresh_windows();
                });
            }
            "largereport" => {
                assert_eq!(self.large_probe.remaining, 0);
                let metrics = self.body_navigation.metrics.borrow();
                assert!(metrics.max_rows < 256);
                assert!(metrics.kinds != 0);
                let mut build = metrics.samples.clone();
                let mut frames = self.large_probe.intervals.clone();
                let mut draw = self.large_probe.draw_ms.clone();
                draw.sort_by(f64::total_cmp);
                build.sort_by(f64::total_cmp);
                frames.sort_by(f64::total_cmp);
                assert!(!build.is_empty() && !frames.is_empty());
                let p = |s: &[f64], fraction: f64| s[((s.len() - 1) as f64 * fraction) as usize];
                eprintln!(
                    "ACW_NATIVE_SCROLL_OBSERVATION cadence=explicit-scene-not-gpu label={} row_build_p50_ms={:.3} row_build_p95_ms={:.3} callback_p50_ms={:.3} callback_p95_ms={:.3} max_visible_rows={} syntax_roles={}",
                    arg,
                    p(&build, 0.5),
                    p(&build, 0.95),
                    p(&frames, 0.5),
                    p(&frames, 0.95),
                    metrics.max_rows,
                    metrics.kinds
                );
                if !draw.is_empty() {
                    eprintln!(
                        "ACW_NATIVE_SCENE_CPU_MS p50={:.3} p95={:.3}",
                        p(&draw, 0.5),
                        p(&draw, 0.95)
                    );
                }
                let mut cpu = self.large_probe.thread_ms.clone();
                cpu.sort_by(f64::total_cmp);
                if !cpu.is_empty() {
                    eprintln!(
                        "ACW_NATIVE_SCENE_THREAD_CPU_MS p50={:.3} p95={:.3}",
                        p(&cpu, 0.5),
                        p(&cpu, 0.95)
                    );
                }
            }
            "largecolors" => {
                let mask = self.body_navigation.metrics.borrow().kinds;
                for kind in [
                    acw::format::TokenKind::Key,
                    acw::format::TokenKind::String,
                    acw::format::TokenKind::Number,
                    acw::format::TokenKind::Literal,
                    acw::format::TokenKind::Punct,
                ] {
                    assert!(mask & (1 << (kind as u8)) != 0, "expected syntax role");
                }
                eprintln!("ACW_LARGE_SYNTAX_ROLES_OK");
            }
            "largeraw" => self.set_body_view(BodyViewMode::Raw, cx),
            "largehorizontal" => {
                let handle = self.body_scroll.0.borrow().base_handle.clone();
                let offset = handle.offset();
                handle.set_offset(point(-self.body_navigation.width * 0.65, offset.y));
                eprintln!("ACW_LARGE_HORIZONTAL_SCROLL_OK");
            }
            "largepretty" => self.set_body_view(BodyViewMode::Pretty, cx),
            "largesearchcheck" => {
                assert!(!self.body_search.pending);
                let found = self.find_matches(cx);
                assert!(!found.is_empty());
                assert!(found[0].line > 1000);
                eprintln!("ACW_LARGE_TAIL_SEARCH_OK");
            }
            "largeclosedfind" => self.with_window(cx, |this, w, cx| this.close_find(w, cx)),
            "largelimit" => {
                let entry = self.history.newest_for(self.active).unwrap();
                assert!(matches!(
                    entry.run.outcome,
                    RunOutcome::Failed(RunError::BodyTooLarge { .. })
                ));
                eprintln!("ACW_LARGE_BODY_LIMIT_ENFORCED_OK");
            }
            "largeclear" => {
                for d in &mut self.requests {
                    d.presentation_task = None;
                    d.pending_run = None;
                    d.shown_body = None;
                    d.shown_run = None;
                }
                self.history.clear();
                self.body_search = Default::default();
                self.body_navigation = Default::default();
                self.body_scroll = gpui::UniformListScrollHandle::new();
            }
            "largecancel" => {
                let number = self.active_draft().shown_run.unwrap();
                let shown = self.active_draft().shown_body_view;
                let target = if shown == BodyViewMode::Raw {
                    BodyViewMode::Pretty
                } else {
                    BodyViewMode::Raw
                };
                self.set_body_view(target, cx);
                self.cancel_active(cx);
                assert_eq!(
                    self.active_draft().body_view,
                    shown,
                    "cancel restores selected mode"
                );
                assert_eq!(self.active_draft().shown_run, Some(number));
                self.set_body_view(target, cx);
                assert!(
                    self.active_draft().pending_run.is_some(),
                    "cancelled mode can be retried"
                );
                self.send_request(self.active, cx);
                self.cancel_active(cx);
                assert!(
                    self.active_draft().pending_run.is_none()
                        && self.active_draft().presentation_task.is_none()
                        && self.active_draft().in_flight.is_none()
                );
                assert_eq!(self.active_draft().body_view, shown);
                eprintln!("ACW_LARGE_PRESENTATION_CANCEL_OK");
            }
            "largeview" => self.set_response_tab(self.active, ResponseTab::Body, cx),
            _ => return false,
        }
        cx.notify();
        true
    }
}

pub(super) fn thread_time() -> Option<f64> {
    #[cfg(unix)]
    {
        let mut value = libc::timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        // SAFETY: the clock writes only to a valid, initialized timespec.
        if unsafe { libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut value) } == 0 {
            return Some(value.tv_sec as f64 * 1000. + value.tv_nsec as f64 / 1_000_000.);
        }
    }
    None
}
