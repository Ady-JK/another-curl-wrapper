//! Synthetic editable-line scene measurements; never a GPU/presentation FPS claim.
use super::{AcwApp, request::RequestTab};
use gpui::{
    AnyWindowHandle, AppContext, AsyncApp, ScrollDelta, ScrollWheelEvent, WeakEntity, point, px,
};
use std::time::{Duration, Instant};

pub(super) async fn run(
    owner: &WeakEntity<AcwApp>,
    spec: &str,
    window: AnyWindowHandle,
    cx: &mut AsyncApp,
) {
    let (bytes, kind) = spec.split_once(',').expect("bytes,ascii|unicode");
    let bytes: usize = bytes.parse().unwrap();
    assert!((1024..=2 * 1024 * 1024).contains(&bytes));
    let pattern = match kind {
        "ascii" => "local-0123456789 ",
        "unicode" => "café Ελληνικά 中文 👩🏽‍💻 العربية ",
        _ => panic!("synthetic text kind"),
    };
    let mut text = pattern.repeat(bytes / pattern.len() + 1);
    let mut end = bytes;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text.truncate(end);
    let field = owner
        .update(cx, |app, cx| {
            crate::ui::scroll_audit::enable();
            app.draft_mut(app.active).unwrap().request_tab = RequestTab::Body;
            app.set_body_mode(app.active, acw::domain::body::BodyMode::Text, cx);
            let field = app.active_draft().body.clone();
            field.update(cx, |f, cx| f.set_text(&text, cx));
            crate::ui::scroll_audit::watch_field(field.entity_id(), "long-editable-line");
            cx.notify();
            field
        })
        .unwrap();
    cx.background_executor()
        .timer(Duration::from_millis(25))
        .await;
    let first = Instant::now();
    cx.update_window(window, |_, w, cx| {
        w.refresh();
        w.draw(cx).clear();
    })
    .unwrap();
    let first_ms = first.elapsed().as_secs_f64() * 1000.;
    let initial =
        crate::ui::scroll_audit::snapshot("long-editable-line").expect("visible body field");
    assert!(initial.max.width > px(1000.));
    let mut times = Vec::new();
    for _ in 0..16 {
        cx.update_window(window, |_, w, cx| {
            field.update(cx, |f, cx| {
                f.audit_scroll(
                    &ScrollWheelEvent {
                        position: initial.bounds.center(),
                        delta: ScrollDelta::Pixels(point(px(7.25), px(0.))),
                        ..Default::default()
                    },
                    w,
                    cx,
                )
            })
        })
        .unwrap();
        cx.background_executor()
            .timer(Duration::from_millis(1))
            .await;
        let began = Instant::now();
        cx.update_window(window, |_, w, cx| w.draw(cx).clear())
            .unwrap();
        times.push(began.elapsed().as_secs_f64() * 1000.);
    }
    let last = crate::ui::scroll_audit::snapshot("long-editable-line").unwrap();
    assert!(last.offset.x < initial.offset.x);
    assert_eq!(
        field.read_with(cx, |f, _| f.text().to_owned()).unwrap(),
        text
    );
    times.sort_by(f64::total_cmp);
    eprintln!(
        "ACW_EDITABLE_LINE_SCENE {}",
        serde_json::json!({"bytes":text.len(),"kind":kind,"input":"controller","forced_draw":true,"first_scene_ms":first_ms,"p50_ms":times[8],"p95_ms":times[15],"samples":times.len()})
    );
}
