//! Cache invalidation checks for the native font picker.
use super::AcwApp;
use gpui::{AnyWindowHandle, AppContext, AsyncApp};
use std::time::Duration;
/// Exercise model notifications without the script runner's cache-bypassing refresh.
pub(super) async fn run(
    owner: &gpui::WeakEntity<AcwApp>,
    window: AnyWindowHandle,
    cx: &mut AsyncApp,
) {
    let (name, total) = owner
        .update(cx, |app, _| {
            (
                app.appearance_editor.fonts.last().unwrap().clone(),
                app.appearance_editor.fonts.len(),
            )
        })
        .unwrap();
    for query in [name, "__acw_unmatched_font_fixture__".into(), String::new()] {
        let expected = owner
            .update(cx, |app, cx| {
                app.appearance_editor.rendered_font_count.set(usize::MAX);
                app.appearance_editor.search.update(cx, |field, cx| {
                    field.set_text(&query, cx);
                    cx.emit(crate::ui::components::text_field::TextFieldEvent::Changed);
                });
                app.filtered_fonts(cx).len()
            })
            .unwrap();
        if !query.is_empty() && !query.starts_with("__acw_") {
            assert!(
                expected > 0 && expected < total,
                "fixture must select a strict subset without changing card geometry"
            );
        }
        cx.background_executor()
            .timer(Duration::from_millis(150))
            .await;
        // A cache-preserving draw also supports an occluded desktop, without hiding
        // missing model invalidation behind Window::refresh.
        let needs_draw = owner
            .update(cx, |app, _| {
                app.appearance_editor.rendered_font_count.get() == usize::MAX
            })
            .unwrap();
        if needs_draw {
            cx.update_window(window, |_, w, cx| w.draw(cx).clear())
                .unwrap();
            eprintln!("ACW_FONT_QUERY_FALLBACK_DRAW");
        }
        owner
            .update(cx, |app, _| {
                assert_eq!(
                    app.appearance_editor.rendered_font_count.get(),
                    expected,
                    "font cache did not refresh after query edit"
                )
            })
            .unwrap();
    }
    eprintln!("ACW_FONT_FILTER_RENDER_INVALIDATION_OK");
    eprintln!("ACW_FONT_FILTER_RESTORE_OK");
}
