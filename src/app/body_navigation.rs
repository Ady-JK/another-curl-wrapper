//! Continuous logical scrolling with small, rebased pixel coordinates.
use super::{AcwApp, request::BodyViewMode};
use crate::ui::theme;
use acw::domain::layout::VirtualRows;
use gpui::{
    Bounds, Context, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, TextRun, Window, font,
    point, px,
};
use std::{cell::Cell, rc::Rc};
#[derive(Default)]
pub(super) struct BodyNavigation {
    pub rows: VirtualRows,
    key: Option<(u64, BodyViewMode)>,
    font_revision: u64,
    line_height: f64,
    pub width: Pixels,
    pub glyph_width: Option<Pixels>,
    pub bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    pub dragging: bool,
    grip: f64,
    pub copying: bool,
    pub cache: Rc<std::cell::RefCell<super::body_rows::BodyRows>>,
    #[cfg(debug_assertions)]
    pub metrics: Rc<std::cell::RefCell<BodyMetrics>>,
}
#[cfg(debug_assertions)]
#[derive(Default)]
pub(super) struct BodyMetrics {
    pub samples: Vec<f64>,
    pub max_rows: usize,
    pub last_range: std::ops::Range<usize>,
    pub kinds: u8,
}
impl AcwApp {
    pub(super) fn sync_body_navigation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let draft = self.active_draft();
        let key = draft.shown_run.map(|n| (n, draft.shown_body_view));
        let body = draft.shown_body.clone();
        let changed = self.body_navigation.key != key;
        if changed {
            self.body_navigation = BodyNavigation {
                key,
                ..Default::default()
            };
            self.body_scroll = gpui::UniformListScrollHandle::new();
            self.body_cursor = 0;
            self.find_restart(cx);
        }
        let Some(body) = body else {
            return;
        };
        self.body_navigation.rows.total = body.row_count() + usize::from(body.hidden_bytes > 0);
        let height = theme::editor_line_height().to_f64();
        let revision = theme::font_revision();
        if changed || self.body_navigation.font_revision != revision {
            let offset = self.body_scroll.0.borrow().base_handle.offset();
            let top = self
                .body_navigation
                .rows
                .top(-offset.y.to_f64(), self.body_navigation.line_height)
                .floor() as usize;
            let measured = body
                .rows(body.measure_line..body.measure_line + 1)
                .pop()
                .map(|r| r.text)
                .unwrap_or_default();
            let run = TextRun {
                len: measured.len(),
                font: font(theme::font_mono()),
                color: theme::rgb(theme::TEXT).into(),
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let width = window
                .text_system()
                .shape_line(measured.into(), theme::editor_size(), &[run], None)
                .width;
            let digits = (body.row_count().max(1).ilog10() + 1).max(4) as f32;
            let gutter = px(digits * theme::editor_size().to_f64() as f32 * 0.7 + 20.);
            self.body_navigation.width = width + gutter + px(16.);
            let mut glyph_width = None;
            let mut fixed = true;
            for c in ['M', 'i', 'W', ' ', '0', '"', '.', '_'] {
                let sample = c.to_string();
                let run = TextRun {
                    len: sample.len(),
                    font: font(theme::font_mono()),
                    color: theme::rgb(theme::TEXT).into(),
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                };
                let w = window
                    .text_system()
                    .shape_line(sample.into(), theme::editor_size(), &[run], None)
                    .width;
                if glyph_width.is_some_and(|old: Pixels| (old - w).abs() > px(0.01)) {
                    fixed = false;
                }
                glyph_width = Some(w);
            }
            self.body_navigation.glyph_width = if fixed { glyph_width } else { None };
            self.body_navigation.font_revision = revision;
            self.body_navigation.line_height = height;
            if !changed {
                let local = self.body_navigation.rows.locate(top);
                self.body_scroll
                    .scroll_to_item_strict(local, gpui::ScrollStrategy::Top);
            }
        }
        if self
            .body_scroll
            .0
            .borrow()
            .deferred_scroll_to_item
            .is_some()
        {
            window.request_animation_frame();
            return;
        }
        let handle = self.body_scroll.0.borrow().base_handle.clone();
        let offset = handle.offset();
        if let Some(y) = self.body_navigation.rows.rebase(-offset.y.to_f64(), height) {
            handle.set_offset(point(offset.x, px(-y as f32)));
        }
    }
    pub(super) fn body_top_row(&self) -> f64 {
        let offset = self.body_scroll.0.borrow().base_handle.offset();
        self.body_navigation
            .rows
            .top(-offset.y.to_f64(), theme::editor_line_height().to_f64())
    }
    pub(super) fn begin_body_scroll(
        &mut self,
        event: &MouseDownEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.body_navigation.dragging = true;
        if let Some(bounds) = self.body_navigation.bounds.get() {
            let height = bounds.size.height.to_f64().max(1.);
            let visible = height / theme::editor_line_height().to_f64();
            let total = self.body_navigation.rows.total.max(1) as f64;
            let thumb = (height * visible / total).clamp(24f64.min(height), height);
            let top =
                (height - thumb) * (self.body_top_row() / (total - visible).max(1.)).clamp(0., 1.);
            let hit = (event.position.y - bounds.top()).to_f64() - top;
            self.body_navigation.grip = if (0. ..=thumb).contains(&hit) {
                hit
            } else {
                thumb / 2.
            };
        }
        self.body_scroll_to_pointer(event.position.y, cx);
        cx.stop_propagation();
    }
    pub(super) fn drag_body_scroll(
        &mut self,
        event: &MouseMoveEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.body_navigation.dragging {
            if event.pressed_button != Some(MouseButton::Left) {
                self.body_navigation.dragging = false;
                return;
            }
            self.body_scroll_to_pointer(event.position.y, cx);
        }
    }
    fn body_scroll_to_pointer(&mut self, y: Pixels, cx: &mut Context<Self>) {
        let Some(bounds) = self.body_navigation.bounds.get() else {
            return;
        };
        let height = bounds.size.height.to_f64().max(1.);
        let visible = height / theme::editor_line_height().to_f64();
        let thumb = (height * visible / self.body_navigation.rows.total.max(1) as f64)
            .clamp(24f64.min(height), height);
        let fraction =
            ((y - bounds.top()).to_f64() - self.body_navigation.grip) / (height - thumb).max(1.);
        let max_top = (self.body_navigation.rows.total as f64 - visible).max(0.);
        let target = (fraction.clamp(0., 1.) * max_top).round() as usize;
        let local = self.body_navigation.rows.locate(target);
        self.body_scroll
            .scroll_to_item_strict(local, gpui::ScrollStrategy::Top);
        cx.notify();
    }
    pub(super) fn end_body_scroll(
        &mut self,
        _: &gpui::MouseUpEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.body_navigation.dragging {
            self.body_navigation.dragging = false;
            cx.notify();
        }
    }
}
