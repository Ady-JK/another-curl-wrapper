//! UI-thread palette and typography, shared by toolkit-independent components.
use super::theme;
use acw::domain::appearance::AppearancePreferences;
use gpui::{Pixels, Rgba, SharedString, px};
use std::cell::RefCell;
struct Runtime {
    source: AppearancePreferences,
    system_light: bool,
    light: bool,
    interface: SharedString,
    editor: SharedString,
    revision: u64,
}
thread_local! {static ACTIVE:RefCell<Runtime>=RefCell::new(Runtime{source:Default::default(),system_light:false,light:false,interface:".SystemUIFont".into(),editor:theme::FONT_MONO.into(),revision:0});}
pub fn apply(p: &AppearancePreferences, system_light: bool, fonts: &[String]) -> bool {
    ACTIVE.with(|cell| {
        let mut r = cell.borrow_mut();
        if r.source == *p && r.system_light == system_light && r.revision > 0 {
            return false;
        }
        let interface = if p.interface_font == ".SystemUIFont" || fonts.contains(&p.interface_font)
        {
            p.interface_font.as_str()
        } else {
            ".SystemUIFont"
        };
        let preferred = p.editor_font.as_deref().unwrap_or(theme::FONT_MONO);
        let editor = if fonts.iter().any(|f| f == preferred) {
            preferred
        } else if fonts.iter().any(|f| f == theme::FONT_MONO) {
            theme::FONT_MONO
        } else {
            ".SystemUIFont"
        };
        if r.interface.as_ref() != interface
            || r.editor.as_ref() != editor
            || r.source.interface_size != p.interface_size
            || r.source.editor_size != p.editor_size
            || r.revision == 0
        {
            r.revision += 1;
        }
        r.interface = interface.to_owned().into();
        r.editor = editor.to_owned().into();
        r.light = p.theme.is_light(system_light);
        r.system_light = system_light;
        r.source = p.clone();
        true
    })
}
pub fn reduced_motion() -> bool {
    ACTIVE.with(|r| r.borrow().source.reduced_motion)
}
/// Finite transitions only; repeating animations must be omitted in reduced motion.
pub fn motion_duration(ms: u64) -> std::time::Duration {
    std::time::Duration::from_millis(if reduced_motion() { 1 } else { ms })
}
/// Native blur is optional and currently enabled only on the verified macOS backend.
pub fn chrome_background() -> Rgba {
    let mut color = rgb(theme::BG_WINDOW);
    if cfg!(target_os = "macos") && ACTIVE.with(|r| r.borrow().source.transparency) {
        color.a = 0.96;
    }
    color
}
pub fn font_ui() -> SharedString {
    ACTIVE.with(|r| r.borrow().interface.clone())
}
pub fn font_mono() -> SharedString {
    ACTIVE.with(|r| r.borrow().editor.clone())
}
pub fn editor_size() -> Pixels {
    px(ACTIVE.with(|r| r.borrow().source.editor_size))
}
pub fn editor_line_height() -> Pixels {
    (editor_size() * 1.55).max(px(20.))
}
pub fn input_height() -> Pixels {
    (editor_line_height() + px(12.)).max(px(40.))
}
pub fn ui_size(base: f32) -> Pixels {
    px(ACTIVE.with(|r| base * r.borrow().source.interface_size / 16.))
}
pub fn font_revision() -> u64 {
    ACTIVE.with(|r| r.borrow().revision)
}
pub fn is_light() -> bool {
    ACTIVE.with(|r| r.borrow().light)
}
pub fn rgb(value: u32) -> Rgba {
    gpui::rgb(if is_light() {
        theme::light_color(value)
    } else {
        value
    })
}
pub fn rgba(value: u32) -> Rgba {
    gpui::rgba(if is_light() {
        theme::light_rgba(value)
    } else {
        value
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn luminance(c: Rgba) -> f32 {
        fn linear(v: f32) -> f32 {
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * linear(c.r) + 0.7152 * linear(c.g) + 0.0722 * linear(c.b)
    }
    fn contrast(a: Rgba, b: Rgba) -> f32 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
    #[test]
    fn light_and_dark_keep_text_readable_on_every_surface() {
        for mode in [
            acw::domain::appearance::ThemeMode::Dark,
            acw::domain::appearance::ThemeMode::Light,
        ] {
            let p = AppearancePreferences {
                theme: mode,
                ..Default::default()
            };
            apply(&p, false, &[]);
            for bg in [
                theme::BG_WINDOW,
                theme::BG_PANEL,
                theme::BG_INPUT,
                theme::BG_SIDEBAR,
            ] {
                for fg in [
                    theme::TEXT,
                    theme::TEXT_MUTED,
                    theme::TEXT_DIM,
                    theme::JSON_KEY,
                    theme::JSON_STRING,
                    theme::JSON_NUMBER,
                    theme::JSON_LITERAL,
                    theme::JSON_PUNCT,
                ] {
                    assert!(
                        contrast(rgb(fg), rgb(bg)) >= 4.5,
                        "text {fg:x} on {bg:x} in {mode:?}"
                    );
                }
            }
            assert!(contrast(rgb(theme::ACCENT_TEXT), rgb(theme::ACCENT)) >= 4.5);
        }
    }
    #[test]
    fn color_changes_preserve_font_metrics_and_missing_fonts_fall_back() {
        let mut p = AppearancePreferences::default();
        apply(&p, false, &[]);
        let revision = font_revision();
        p.theme = acw::domain::appearance::ThemeMode::Light;
        apply(&p, false, &[]);
        assert_eq!(font_revision(), revision);
        p.editor_size = 20.;
        p.editor_font = Some("Unavailable fixture font".into());
        apply(&p, false, &[]);
        assert_eq!(font_mono().as_ref(), ".SystemUIFont");
        assert!(font_revision() > revision);
        assert_eq!(editor_size(), px(20.));
    }
    #[test]
    fn translucent_chrome_keeps_captions_readable_over_light_and_dark_backdrops() {
        for mode in [
            acw::domain::appearance::ThemeMode::Dark,
            acw::domain::appearance::ThemeMode::Light,
        ] {
            apply(
                &AppearancePreferences {
                    theme: mode,
                    transparency: true,
                    ..Default::default()
                },
                false,
                &[],
            );
            let tint = chrome_background();
            for backdrop in [0., 1.] {
                let mut composed = tint;
                composed.r = tint.r * tint.a + backdrop * (1. - tint.a);
                composed.g = tint.g * tint.a + backdrop * (1. - tint.a);
                composed.b = tint.b * tint.a + backdrop * (1. - tint.a);
                composed.a = 1.;
                assert!(contrast(rgb(theme::TEXT_DIM), composed) >= 4.5);
            }
        }
    }
}
