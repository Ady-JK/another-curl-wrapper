//! Every drag and reset goes through the same bounded domain calculations.
use super::AcwApp;
use acw::domain::layout::{PaneLayout, ResizeRegion};
use gpui::{Context, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, Window, px};
pub(super) struct ResizeDrag {
    pub region: ResizeRegion,
    pub origin: Point<Pixels>,
    pub initial: f32,
    pub available: f32,
    pub horizontal: bool,
    pub reverse: bool,
}
impl AcwApp {
    pub(super) fn sidebar_width(&self, window_width: f32) -> f32 {
        ResizeRegion::Sidebar.bounded(self.view_preferences.sidebar_width, window_width)
    }
    pub(super) fn sidebar_extent(&self, window_width: f32) -> f32 {
        if self.projects.active.is_none() || self.view == super::MainView::Settings {
            0.
        } else if let Some(extent) = self.sidebar_motion {
            extent
        } else if self.view_preferences.sidebar_collapsed {
            44.
        } else {
            self.sidebar_width(window_width) + 8.
        }
    }
    pub(super) fn main_width(&self, window: &Window) -> f32 {
        let width = window.viewport_size().width.to_f64() as f32;
        (width - self.sidebar_extent(width)).max(1.)
    }
    pub(super) fn request_width(&self, window: &Window) -> f32 {
        let width = self.main_width(window);
        let p = &self.view_preferences;
        if self.workbench_layout(width) == PaneLayout::SideBySide
            && !p.request_collapsed
            && !p.response_collapsed
        {
            p.bounded_width(width - 8.)
        } else {
            width
        }
    }
    fn region_value(&self, region: ResizeRegion) -> f32 {
        let p = &self.view_preferences;
        match region {
            ResizeRegion::Sidebar => p.sidebar_width,
            ResizeRegion::RequestWidth => p.request_width,
            ResizeRegion::RequestHeight => self.request_height.to_f64() as f32,
            ResizeRegion::CaptureWidth => p.capture_width,
            ResizeRegion::CaptureHeight => p.capture_height,
            ResizeRegion::SettingsNav => p.settings_nav_width,
            ResizeRegion::History => p.history_height,
            ResizeRegion::FlowDetails => p.flow_detail_height,
            ResizeRegion::KeyValue => p.key_column_ratio,
            ResizeRegion::ResponseKeys => p.response_key_ratio,
        }
    }
    pub(super) fn set_region_value(&mut self, region: ResizeRegion, value: f32) {
        let p = &mut self.view_preferences;
        match region {
            ResizeRegion::Sidebar => p.sidebar_width = value,
            ResizeRegion::RequestWidth => p.request_width = value,
            ResizeRegion::RequestHeight => self.request_height = px(value),
            ResizeRegion::CaptureWidth => p.capture_width = value,
            ResizeRegion::CaptureHeight => p.capture_height = value,
            ResizeRegion::SettingsNav => p.settings_nav_width = value,
            ResizeRegion::History => p.history_height = value,
            ResizeRegion::FlowDetails => p.flow_detail_height = value,
            ResizeRegion::KeyValue => p.key_column_ratio = value,
            ResizeRegion::ResponseKeys => p.response_key_ratio = value,
        }
    }
    pub(super) fn begin_resize(
        &mut self,
        region: ResizeRegion,
        available: f32,
        horizontal: bool,
        reverse: bool,
        event: &MouseDownEvent,
        cx: &mut Context<Self>,
    ) {
        if event.click_count == 2 {
            self.drag = None;
            self.set_region_value(region, region.default_value());
            self.mark_dirty(cx);
            return;
        }
        self.drag = Some(ResizeDrag {
            region,
            origin: event.position,
            initial: region.bounded(self.region_value(region), available),
            available,
            horizontal,
            reverse,
        });
        cx.stop_propagation();
        cx.notify();
    }
    pub(super) fn drag_splitter(
        &mut self,
        event: &MouseMoveEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.drag.is_some() && event.pressed_button != Some(gpui::MouseButton::Left) {
            self.drag = None;
            self.mark_dirty(cx);
            return;
        }
        let Some(d) = &self.drag else { return };
        let delta = if d.horizontal {
            event.position.x - d.origin.x
        } else {
            event.position.y - d.origin.y
        };
        let delta = delta.to_f64() as f32 * if d.reverse { -1. } else { 1. };
        let (region, value) = (d.region, d.region.drag(d.initial, delta, d.available));
        self.set_region_value(region, value);
        cx.notify();
    }
    pub(super) fn end_drag(&mut self, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.drag.take().is_some() {
            self.mark_dirty(cx);
        }
    }
    pub(super) fn reset_layout(&mut self, cx: &mut Context<Self>) {
        let hints = self.view_preferences.keyboard_hints;
        self.view_preferences = Default::default();
        self.view_preferences.keyboard_hints = hints;
        self.request_height = px(300.);
        self.drag = None;
        self.sidebar_motion = None;
        self.sidebar_transition = None;
        self.mark_dirty(cx);
    }
}
