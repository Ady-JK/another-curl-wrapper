//! Explicit development-only observations of normal display scheduling during scrolling.
use super::AcwApp;
use gpui::{AnyWindowHandle, App, AppContext, AsyncApp, Context, Window, point, px};
use std::{
    cell::RefCell,
    time::{Duration, Instant},
};
#[derive(Default)]
struct Trace {
    generation: u64,
    active: bool,
    frame_input: bool,
    frame_events: usize,
    direction: f32,
    start: Option<Instant>,
    frames: Vec<f64>,
    key: Option<String>,
    offset_min: f64,
    offset_max: f64,
    root_renders: usize,
    regions: std::collections::BTreeMap<&'static str, usize>,
}
thread_local! {static TRACE:RefCell<Trace>=RefCell::default();}
pub(super) fn root_render() {
    TRACE.with(|s| {
        let mut s = s.borrow_mut();
        if s.active {
            s.root_renders += 1;
        }
    });
}
pub(super) fn region_render(kind: &'static str) {
    TRACE.with(|s| {
        let mut s = s.borrow_mut();
        if s.active {
            *s.regions.entry(kind).or_default() += 1;
        }
    });
}
fn sample_offset(trace: &mut Trace) {
    if let Some(snapshot) = trace
        .key
        .as_deref()
        .and_then(crate::ui::scroll_audit::snapshot)
    {
        let y = snapshot.offset.y.to_f64();
        trace.offset_min = trace.offset_min.min(y);
        trace.offset_max = trace.offset_max.max(y);
    }
}
fn frame(w: &mut Window, cx: &mut App, generation: u64) {
    let (active, input) = TRACE.with(|s| {
        let mut s = s.borrow_mut();
        if !s.active || s.generation != generation {
            return (false, None);
        }
        let elapsed = s.start.unwrap().elapsed().as_secs_f64() * 1000.;
        s.frames.push(elapsed);
        sample_offset(&mut s);
        let input = if s.frame_input {
            let key = s.key.clone().unwrap();
            let region = crate::ui::scroll_audit::snapshot(&key).unwrap();
            if region.offset.y.abs() >= region.max.height - px(15.) {
                s.direction = 1.;
            } else if region.offset.y.abs() <= px(0.) {
                s.direction = -1.;
            }
            s.frame_events += 1;
            Some((key, s.direction * 7.25))
        } else {
            None
        };
        (true, input)
    });
    if let Some((key, delta)) = input {
        dispatch(w, &key, delta, cx);
    }
    if active {
        w.on_next_frame(move |w, cx| frame(w, cx, generation));
    }
}
const INPUT: &str = "controller";
fn dispatch(w: &mut Window, key: &str, delta: f32, cx: &mut App) {
    let bounds = crate::ui::scroll_audit::snapshot(key)
        .expect("rendered region")
        .bounds;
    let at = bounds.center();
    let _ = (w, at, cx);
    crate::ui::scroll_audit::nudge(key, point(px(0.), px(delta)));
}
// Native wheel dispatch is supplied only by the isolated GPUI
// test build. The checked-in controller path is labeled and rejected as cadence
// evidence by the runner.
pub(super) async fn run(spec: &str, window: AnyWindowHandle, cx: &mut AsyncApp) {
    let initialize_audit = !crate::ui::scroll_audit::enabled();
    crate::ui::scroll_audit::enable();
    cx.update_window(window, |_, window, cx| {
        window.activate_window();
        cx.activate(true);
        if initialize_audit {
            window.refresh();
        }
    })
    .unwrap();
    cx.background_executor()
        .timer(Duration::from_millis(150))
        .await;
    let mut args = spec.split(',');
    let key = args.next().unwrap().to_owned();
    let duration = args.next().unwrap_or("2000").parse::<u64>().unwrap();
    let mode = args.next();
    let cache_only = mode == Some("cache");
    let frame_input = mode == Some("frame");
    // A locked/occluded desktop can keep the initial picker on screen while
    // scripted model edits continue. Never treat a missing viewport as a trace.
    let ready = Instant::now();
    while crate::ui::scroll_audit::snapshot(&key).is_none() {
        assert!(
            ready.elapsed() < Duration::from_secs(5),
            "native scroll viewport was not presented; keep ACW visible and the desktop unlocked"
        );
        cx.background_executor()
            .timer(Duration::from_millis(50))
            .await;
    }
    if cache_only {
        // Settle setup invalidation before checking wheel-driven cache reuse.
        // This explicit draw is correctness-only and never a display sample.
        cx.update_window(window, |_, w, cx| w.draw(cx).clear())
            .unwrap();
        cx.background_executor()
            .timer(Duration::from_millis(10))
            .await;
    }
    let initial = crate::ui::scroll_audit::snapshot(&key).unwrap();
    let generation = TRACE.with(|s| {
        let mut s = s.borrow_mut();
        let generation = s.generation + 1;
        *s = Trace {
            generation,
            active: true,
            frame_input,
            direction: -1.,
            offset_min: initial.offset.y.to_f64(),
            offset_max: initial.offset.y.to_f64(),
            start: Some(Instant::now()),
            key: Some(key.clone()),
            ..Default::default()
        };
        generation
    });
    cx.update_window(window, |_, w, cx| frame(w, cx, generation))
        .unwrap();
    let phase_start = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis();
    eprintln!(
        "ACW_SCROLL_BEGIN {}",
        serde_json::json!({"region":key,"unix_ms":phase_start,"duration_ms":duration})
    );
    let start = Instant::now();
    let mut events = 0;
    let mut direction = -1.;
    let mut late = Vec::new();
    let period = Duration::from_secs_f64(1. / 120.);
    if frame_input {
        cx.background_executor()
            .timer(Duration::from_millis(duration))
            .await;
        events = TRACE.with(|s| {
            let mut s = s.borrow_mut();
            s.frame_input = false;
            s.frame_events as u32
        });
    } else {
        while start.elapsed() < Duration::from_millis(duration) {
            let deadline = start + period * events;
            if let Some(delay) = deadline.checked_duration_since(Instant::now()) {
                cx.background_executor().timer(delay).await;
            }
            late.push(
                Instant::now()
                    .saturating_duration_since(deadline)
                    .as_secs_f64()
                    * 1000.,
            );
            cx.update_window(window, |_, w, cx| {
                let s = crate::ui::scroll_audit::snapshot(&key).unwrap();
                let offset = s.offset.y.abs();
                if offset >= s.max.height - px(15.) {
                    direction = 1.;
                } else if offset <= px(0.) {
                    direction = -1.;
                }
                dispatch(w, &key, direction * 7.25, cx);
            })
            .unwrap();
            if cache_only {
                // Flush model notifications, then exercise view caches without a
                // window refresh. This is an invalidation test, not a cadence test.
                cx.background_executor()
                    .timer(Duration::from_millis(1))
                    .await;
                cx.update_window(window, |_, w, cx| w.draw(cx).clear())
                    .unwrap();
                TRACE.with(|s| sample_offset(&mut s.borrow_mut()));
            }
            events += 1;
        }
    }
    cx.background_executor()
        .timer(Duration::from_millis(80))
        .await;
    let (frames, root, regions, offset_range) = TRACE.with(|s| {
        let mut s = s.borrow_mut();
        s.active = false;
        (
            s.frames.clone(),
            s.root_renders,
            s.regions.clone(),
            [s.offset_min, s.offset_max],
        )
    });
    let mut intervals = frames.windows(2).map(|f| f[1] - f[0]).collect::<Vec<_>>();
    intervals.sort_by(f64::total_cmp);
    late.sort_by(f64::total_cmp);
    let quantile = |values: &[f64], fraction: f64| {
        values
            .get(((values.len() as f64 * fraction).ceil() as usize).saturating_sub(1))
            .copied()
    };
    let last = crate::ui::scroll_audit::snapshot(&key).unwrap();
    eprintln!(
        "ACW_SCROLL_CADENCE {}",
        serde_json::json!({
            "region": key,
            "phase_start_unix_ms":phase_start,
            "phase_end_unix_ms":std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis(),
            "input": INPUT,
            "input_schedule": if frame_input {"display-frame"} else {"120hz-timer"},
            "initial_offset": [initial.offset.x.to_f64(), initial.offset.y.to_f64()],
            "final_offset": [last.offset.x.to_f64(), last.offset.y.to_f64()],
            "sampled_offset_range_y": offset_range,
            "viewport": [last.bounds.origin.x.to_f64(), last.bounds.origin.y.to_f64(),
                last.bounds.size.width.to_f64(), last.bounds.size.height.to_f64()],
            "events": events,
            "elapsed_ms": start.elapsed().as_secs_f64() * 1000.,
            "window_active": cx.update_window(window, |_, w, _| w.is_window_active()).unwrap(),
            "display_callbacks": frames.len(),
            "frame_interval_p50_ms": quantile(&intervals, 0.5),
            "frame_interval_p95_ms": quantile(&intervals, 0.95),
            "input_lateness_p95_ms": quantile(&late, 0.95),
            "app_renders": root,
            "region_renders": regions,
            "forced_refresh": false,
            "forced_draw": cache_only,
        })
    );
}
/// Check invalidation without the script runner's forced end-of-step draw.
pub(super) async fn model_check(
    owner: &gpui::WeakEntity<AcwApp>,
    window: AnyWindowHandle,
    cx: &mut AsyncApp,
) {
    TRACE.with(|s| {
        let mut s = s.borrow_mut();
        let generation = s.generation + 1;
        *s = Trace {
            generation,
            active: true,
            start: Some(Instant::now()),
            ..Default::default()
        };
    });
    owner.update(cx, |_, cx| cx.notify()).unwrap();
    cx.background_executor()
        .timer(Duration::from_millis(150))
        .await;
    // A locked/occluded desktop can suspend display callbacks. A draw without
    // refresh still exercises GPUI's view cache and the queued model invalidation.
    // Record that fallback explicitly; never use it for cadence measurements.
    let fallback_draw = TRACE.with(|s| s.borrow().root_renders == 0);
    if fallback_draw {
        cx.update_window(window, |_, w, cx| w.draw(cx).clear())
            .unwrap();
    }
    let (root, regions) = TRACE.with(|s| {
        let mut s = s.borrow_mut();
        s.active = false;
        (s.root_renders, s.regions.clone())
    });
    eprintln!(
        "ACW_SCROLL_MODEL_INVALIDATION {}",
        serde_json::json!({"app_renders":root,"region_renders":regions,"forced_refresh":false,"fallback_draw":fallback_draw})
    );
}
impl AcwApp {
    pub(super) fn trace_setup(&mut self, name: &str, cx: &mut Context<Self>) -> bool {
        match name {
            #[cfg(target_os = "macos")]
            "fontpreviewcheck" => self.check_font_preview_cache(),
            "tracemotion" => self.appearance.reduced_motion = false,
            "tracefirst" => {
                let anchor = self.flow_view.anchor.unwrap();
                let first = self.flow_view.rows[0].step.number;
                self.select_flow_step(anchor, first, cx);
            }
            _ => return false,
        }
        cx.notify();
        true
    }
}
