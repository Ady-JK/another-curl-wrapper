//! A single bounded worker prepares visible font samples without UI-thread shaping.
use super::{AcwApp, overlay::Overlay};
use acw::domain::appearance::font_previews::{PreviewCache, PreviewKey};
use gpui::{AnyElement, Context, RenderImage, Task, Window, div, img, prelude::*, px};
use std::{collections::VecDeque, sync::Arc};
#[derive(Clone)]
struct Preview {
    image: Arc<RenderImage>,
    bytes: usize,
}
pub(super) struct FontPreviews {
    cache: PreviewCache<Option<Preview>>,
    queue: VecDeque<PreviewKey>,
    current: Option<PreviewKey>,
    task: Option<Task<()>>,
    #[cfg(debug_assertions)]
    pub completed: usize,
    #[cfg(debug_assertions)]
    pub failed: usize,
}
impl Default for FontPreviews {
    fn default() -> Self {
        Self {
            cache: PreviewCache::new(8 * 1024 * 1024, 192),
            queue: VecDeque::new(),
            current: None,
            task: None,
            #[cfg(debug_assertions)]
            completed: 0,
            #[cfg(debug_assertions)]
            failed: 0,
        }
    }
}
impl AcwApp {
    pub(super) fn prepare_font_previews(
        &mut self,
        fonts: &[String],
        scale: f32,
        cx: &mut Context<Self>,
    ) {
        let color = crate::ui::theme::rgb(crate::ui::theme::TEXT).into();
        let state = &mut self.appearance_editor.previews;
        // Replace stale/offscreen work instead of accumulating a font-library scan.
        state.queue = fonts
            .iter()
            .take(24)
            .filter_map(|font| PreviewKey::new(font, scale, color))
            .filter(|key| !state.cache.contains(key) && state.current.as_ref() != Some(key))
            .collect();
        if state.task.is_some() || state.queue.is_empty() {
            return;
        }
        state.task = Some(cx.spawn(async move |this, cx| {
            loop {
                let next = this
                    .update(cx, |app, _| {
                        let state = &mut app.appearance_editor.previews;
                        if app.overlay != Some(Overlay::FontPicker) {
                            state.queue.clear();
                            return None;
                        }
                        let key = state.queue.pop_front()?;
                        state.current = Some(key.clone());
                        Some(key)
                    })
                    .ok()
                    .flatten();
                let Some(key) = next else {
                    break;
                };
                let render_key = key.clone();
                let ready = cx
                    .background_spawn(async move {
                        let bitmap = crate::ui::font_preview::render(&render_key)?;
                        let bytes = bitmap.bgra.len();
                        let pixels =
                            image::RgbaImage::from_raw(bitmap.width, bitmap.height, bitmap.bgra)?;
                        Some(Preview {
                            image: Arc::new(RenderImage::new(vec![image::Frame::new(pixels)])),
                            bytes,
                        })
                    })
                    .await;
                if this
                    .update(cx, |app, cx| {
                        let state = &mut app.appearance_editor.previews;
                        state.current = None;
                        #[cfg(debug_assertions)]
                        {
                            state.completed += 1;
                            state.failed += usize::from(ready.is_none());
                        }
                        let bytes = ready.as_ref().map_or(0, |r| r.bytes);
                        let removed = state.cache.insert(key, ready, bytes);
                        for old in removed.into_iter().flatten() {
                            cx.drop_image(old.image, None);
                        }
                        if app.overlay == Some(Overlay::FontPicker) {
                            app.scroll_regions.as_ref().unwrap().notify_fonts(cx);
                        }
                    })
                    .is_err()
                {
                    return;
                }
            }
            this.update(cx, |app, _| {
                let state = &mut app.appearance_editor.previews;
                state.task = None;
                state.current = None;
            })
            .ok();
        }));
    }
    #[cfg(debug_assertions)]
    pub(super) fn check_font_preview_cache(&self) {
        let state = &self.appearance_editor.previews;
        assert!(
            state.cache.bytes() <= 8 * 1024 * 1024
                && state.cache.len() <= 192
                && state.queue.len() <= 24
        );
        assert!(
            state.completed > state.failed,
            "at least one native sample must be ready"
        );
        eprintln!(
            "ACW_FONT_PREVIEW_CACHE {}",
            serde_json::json!({"bytes":state.cache.bytes(),"entries":state.cache.len(),"completed":state.completed,"failed":state.failed,"queued":state.queue.len(),"worker":state.task.is_some()})
        );
    }
    pub(super) fn font_preview(&mut self, font: &str, window: &Window) -> AnyElement {
        use crate::ui::{theme, theme::rgb};
        let key = PreviewKey::new(font, window.scale_factor(), rgb(theme::TEXT).into());
        let ready = key.and_then(|key| self.appearance_editor.previews.cache.get(&key).cloned());
        let content = match ready {
            Some(Some(preview)) => img(preview.image).w(px(96.)).h(px(28.)).into_any_element(),
            Some(None) => div()
                .text_xs()
                .text_color(rgb(theme::TEXT_DIM))
                .child("Unavailable")
                .into_any_element(),
            None => div()
                .flex()
                .flex_col()
                .items_end()
                .gap_1()
                .child(
                    div()
                        .w(px(44.))
                        .h(px(4.))
                        .rounded_sm()
                        .bg(rgb(theme::BORDER)),
                )
                .child(
                    div()
                        .w(px(32.))
                        .h(px(4.))
                        .rounded_sm()
                        .bg(rgb(theme::BORDER)),
                )
                .into_any_element(),
        };
        div()
            .flex()
            .items_center()
            .justify_end()
            .w(px(96.))
            .h(px(28.))
            .flex_none()
            .child(content)
            .into_any_element()
    }
}
