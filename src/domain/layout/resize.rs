//! Resize calculations share the same bounds for mouse gestures and restoration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResizeRegion {
    Sidebar,
    RequestWidth,
    RequestHeight,
    CaptureWidth,
    CaptureHeight,
    SettingsNav,
    History,
    FlowDetails,
    KeyValue,
    ResponseKeys,
}
impl ResizeRegion {
    pub fn default_value(self) -> f32 {
        match self {
            Self::Sidebar => 256.,
            Self::RequestWidth => 480.,
            Self::RequestHeight => 300.,
            Self::CaptureWidth => 440.,
            Self::CaptureHeight => 260.,
            Self::SettingsNav => 170.,
            Self::History => 160.,
            Self::FlowDetails => 200.,
            Self::KeyValue => 0.5,
            Self::ResponseKeys => 0.35,
        }
    }
    pub fn bounded(self, value: f32, available: f32) -> f32 {
        let available = if available.is_finite() {
            available.max(1.)
        } else {
            1000.
        };
        let value = if value.is_finite() {
            value
        } else {
            self.default_value()
        };
        let (min, max) = match self {
            Self::Sidebar => (180., (available - 360.).clamp(180., 520.)),
            Self::RequestWidth => (320., (available - 340.).max(320.)),
            Self::RequestHeight => (190., (available - 208.).max(190.)),
            Self::CaptureWidth => (240., (available - 260.).max(240.)),
            Self::CaptureHeight => (160., (available - 180.).max(160.)),
            Self::SettingsNav => (140., (available - 300.).clamp(140., 300.)),
            Self::FlowDetails => (72_f32.min(available * 0.5), (available * 0.5).min(360.)),
            Self::History => (70., (available - 140.).clamp(70., 480.)),
            Self::KeyValue | Self::ResponseKeys => {
                let min = (64. / available).clamp(0.1, 0.5);
                (min, 1. - min)
            }
        };
        value.clamp(min, max)
    }
    pub fn drag(self, start: f32, delta: f32, available: f32) -> f32 {
        let start = if start.is_finite() {
            start
        } else {
            self.default_value()
        };
        let delta = if delta.is_finite() { delta } else { 0. };
        let delta = if matches!(self, Self::KeyValue | Self::ResponseKeys) {
            delta / available.max(1.)
        } else {
            delta
        };
        self.bounded(start + delta, available)
    }
}
