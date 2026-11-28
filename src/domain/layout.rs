//! Persisted layout preferences independent of the window toolkit.
use serde::{Deserialize, Serialize};
mod resize;
pub use resize::ResizeRegion;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PaneLayout {
    #[default]
    SideBySide,
    Stacked,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ViewPreferences {
    pub layout: PaneLayout,
    pub sidebar_width: f32,
    pub capture_width: f32,
    pub capture_height: f32,
    pub settings_nav_width: f32,
    pub history_height: f32,
    pub history_collapsed: bool,
    pub flow_detail_height: f32,
    pub key_column_ratio: f32,
    pub response_key_ratio: f32,
    pub request_width: f32,
    pub request_collapsed: bool,
    pub response_collapsed: bool,
    pub sidebar_collapsed: bool,
    pub keyboard_hints: bool,
}
impl Default for ViewPreferences {
    fn default() -> Self {
        Self {
            layout: PaneLayout::SideBySide,
            sidebar_width: 256.,
            capture_width: 440.,
            capture_height: 260.,
            settings_nav_width: 170.,
            history_height: 160.,
            history_collapsed: false,
            flow_detail_height: 200.,
            key_column_ratio: 0.5,
            response_key_ratio: 0.35,
            request_width: 480.,
            request_collapsed: false,
            response_collapsed: false,
            sidebar_collapsed: false,
            keyboard_hints: false,
        }
    }
}
impl ViewPreferences {
    pub fn effective_layout(&self, available: f32) -> PaneLayout {
        if self.layout == PaneLayout::SideBySide && available >= 720. {
            PaneLayout::SideBySide
        } else {
            PaneLayout::Stacked
        }
    }
    pub fn bounded_width(&self, available: f32) -> f32 {
        ResizeRegion::RequestWidth.bounded(self.request_width, available)
    }
    pub fn toggle_request(&mut self) {
        self.request_collapsed = !self.request_collapsed;
        if self.request_collapsed {
            self.response_collapsed = false;
        }
    }
    pub fn toggle_response(&mut self) {
        self.response_collapsed = !self.response_collapsed;
        if self.response_collapsed {
            self.request_collapsed = false;
        }
    }
    pub fn sanitize(&mut self) {
        self.sidebar_width = ResizeRegion::Sidebar.bounded(self.sidebar_width, 10000.);
        self.capture_width = ResizeRegion::CaptureWidth.bounded(self.capture_width, 2400.);
        self.capture_height = ResizeRegion::CaptureHeight.bounded(self.capture_height, 1800.);
        self.settings_nav_width =
            ResizeRegion::SettingsNav.bounded(self.settings_nav_width, 10000.);
        self.flow_detail_height =
            ResizeRegion::FlowDetails.bounded(self.flow_detail_height, 10000.);
        self.history_height = ResizeRegion::History.bounded(self.history_height, 10000.);
        self.response_key_ratio =
            ResizeRegion::ResponseKeys.bounded(self.response_key_ratio, 10000.);
        self.key_column_ratio = ResizeRegion::KeyValue.bounded(self.key_column_ratio, 10000.);
        if !self.request_width.is_finite() || self.request_width < 320. {
            self.request_width = 480.;
        }
        if self.request_collapsed && self.response_collapsed {
            self.request_collapsed = false;
            self.response_collapsed = false;
        }
    }
}
#[cfg(test)]
mod tests;

#[cfg(test)]
mod resize_tests;

pub mod horizontal;
mod scroll;
pub mod window;
pub use scroll::{SCROLL_WINDOW_ROWS, VirtualRows, field_accepts_wheel};

mod motion;
pub use motion::DrawerSpring;
