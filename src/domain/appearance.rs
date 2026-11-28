//! Persisted appearance preferences, independent of rendering or font discovery.
use serde::{Deserialize, Serialize};
pub mod font_previews;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    System,
    Light,
    #[default]
    Dark,
}
impl ThemeMode {
    pub fn is_light(self, system_light: bool) -> bool {
        match self {
            Self::System => system_light,
            Self::Light => true,
            Self::Dark => false,
        }
    }
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AppearancePreferences {
    pub theme: ThemeMode,
    pub reduced_motion: bool,
    pub transparency: bool,
    pub interface_font: String,
    pub editor_font: Option<String>,
    pub interface_size: f32,
    pub editor_size: f32,
}
impl Default for AppearancePreferences {
    fn default() -> Self {
        Self {
            theme: ThemeMode::Dark,
            reduced_motion: false,
            transparency: true,
            interface_font: ".SystemUIFont".into(),
            editor_font: None,
            interface_size: 16.,
            editor_size: 13.,
        }
    }
}
pub fn valid_font_name(name: &str) -> bool {
    !name.trim().is_empty() && name.chars().count() <= 160 && !name.chars().any(char::is_control)
}
impl AppearancePreferences {
    pub fn sanitize(&mut self) {
        self.interface_size = bounded_size(self.interface_size, 16., 12., 22.);
        self.editor_size = bounded_size(self.editor_size, 13., 10., 26.);
        if !valid_font_name(&self.interface_font) {
            self.interface_font = ".SystemUIFont".into();
        }
        if self
            .editor_font
            .as_ref()
            .is_some_and(|f| !valid_font_name(f))
        {
            self.editor_font = None;
        }
    }
}
fn bounded_size(value: f32, default: f32, min: f32, max: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        default
    }
}
#[cfg(test)]
mod tests;
