//! Live appearance settings use installed fonts; values are saved in the global catalog.
use super::{AcwApp, fields::FieldRole, overlay::Overlay};
use crate::ui::{
    components::text_field::{TextField, TextFieldStyle},
    theme,
};
use acw::domain::appearance::{AppearancePreferences, ThemeMode};
use gpui::{Context, Entity, Window};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum FontTarget {
    Interface,
    Editor,
}
pub(super) struct AppearanceEditor {
    #[cfg(target_os = "macos")]
    pub previews: super::font_previews::FontPreviews,
    #[cfg(debug_assertions)]
    pub rendered_font_count: std::cell::Cell<usize>,
    pub fonts: Vec<String>,
    pub search: Entity<TextField>,
    pub target: FontTarget,
    pub interface_size: Entity<TextField>,
    pub editor_size: Entity<TextField>,
    pub error: Option<String>,
}
impl AppearanceEditor {
    pub fn new(cx: &mut Context<AcwApp>) -> Self {
        let mut fonts = cx.text_system().all_font_names();
        fonts.retain(|f| acw::domain::appearance::valid_font_name(f));
        fonts.sort();
        fonts.dedup();
        Self {
            #[cfg(target_os = "macos")]
            previews: Default::default(),
            #[cfg(debug_assertions)]
            rendered_font_count: std::cell::Cell::new(usize::MAX),
            fonts,
            search: AcwApp::new_field(
                FieldRole::FontSearch,
                false,
                "Search installed fonts",
                TextFieldStyle::body(),
                "",
                cx,
            ),
            target: FontTarget::Editor,
            interface_size: AcwApp::new_field(
                FieldRole::InterfaceSize,
                false,
                "16",
                TextFieldStyle::body(),
                "16",
                cx,
            ),
            editor_size: AcwApp::new_field(
                FieldRole::EditorSize,
                false,
                "13",
                TextFieldStyle::body(),
                "13",
                cx,
            ),
            error: None,
        }
    }
}
impl AcwApp {
    pub(super) fn set_theme(&mut self, mode: ThemeMode, cx: &mut Context<Self>) {
        self.appearance.theme = mode;
        self.mark_dirty(cx);
        cx.refresh_windows();
    }
    pub(super) fn set_font_size(&mut self, target: FontTarget, value: f32, cx: &mut Context<Self>) {
        let (min, max) = if target == FontTarget::Interface {
            (12., 22.)
        } else {
            (10., 26.)
        };
        if !value.is_finite() || !(min..=max).contains(&value) {
            self.appearance_editor.error = Some(format!("Use a font size from {min} to {max} px."));
            cx.notify();
            return;
        }
        let previous = if target == FontTarget::Interface {
            self.appearance.interface_size
        } else {
            self.appearance.editor_size
        };
        if previous == value {
            self.appearance_editor.error = None;
            self.sync_font_size_field(target, cx);
            cx.notify();
            return;
        }
        if target == FontTarget::Interface {
            self.appearance.interface_size = value;
        } else {
            self.appearance.editor_size = value;
        }
        self.appearance_editor.error = None;
        self.sync_font_size_field(target, cx);
        self.mark_dirty(cx);
        cx.refresh_windows();
    }
    fn sync_font_size_field(&mut self, target: FontTarget, cx: &mut Context<Self>) {
        let (field, value) = if target == FontTarget::Interface {
            (
                self.appearance_editor.interface_size.clone(),
                self.appearance.interface_size,
            )
        } else {
            (
                self.appearance_editor.editor_size.clone(),
                self.appearance.editor_size,
            )
        };
        field.update(cx, |f, cx| f.set_text(&value.to_string(), cx));
    }
    pub(super) fn commit_preference_inputs_on_quit(&mut self, cx: &mut Context<Self>) {
        let ui = self
            .appearance_editor
            .interface_size
            .read(cx)
            .text()
            .parse::<f32>()
            .ok();
        let editor = self
            .appearance_editor
            .editor_size
            .read(cx)
            .text()
            .parse::<f32>()
            .ok();
        for (target, value, min, max) in [
            (FontTarget::Interface, ui, 12., 22.),
            (FontTarget::Editor, editor, 10., 26.),
        ] {
            if let Some(value) = value.filter(|v| v.is_finite() && (min..=max).contains(v)) {
                self.set_font_size(target, value, cx);
            }
        }
    }
    pub(super) fn sync_font_size_fields(&mut self, cx: &mut Context<Self>) {
        let ui = self.appearance.interface_size.to_string();
        let editor = self.appearance.editor_size.to_string();
        self.appearance_editor
            .interface_size
            .update(cx, |f, cx| f.set_text(&ui, cx));
        self.appearance_editor
            .editor_size
            .update(cx, |f, cx| f.set_text(&editor, cx));
    }
    pub(super) fn adjust_font_size(
        &mut self,
        target: FontTarget,
        delta: f32,
        cx: &mut Context<Self>,
    ) {
        let (field, current, min, max) = if target == FontTarget::Interface {
            (
                &self.appearance_editor.interface_size,
                self.appearance.interface_size,
                12.,
                22.,
            )
        } else {
            (
                &self.appearance_editor.editor_size,
                self.appearance.editor_size,
                10.,
                26.,
            )
        };
        let typed = field
            .read(cx)
            .text()
            .parse::<f32>()
            .ok()
            .filter(|f| f.is_finite())
            .unwrap_or(current);
        self.set_font_size(target, (typed + delta).clamp(min, max), cx);
    }
    pub(super) fn commit_font_size(&mut self, target: FontTarget, cx: &mut Context<Self>) {
        let field = if target == FontTarget::Interface {
            &self.appearance_editor.interface_size
        } else {
            &self.appearance_editor.editor_size
        };
        let value = field.read(cx).text().parse().unwrap_or(f32::NAN);
        self.set_font_size(target, value, cx);
    }
    pub(super) fn open_font_picker(
        &mut self,
        target: FontTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_overlay(window, cx);
        self.appearance_editor.target = target;
        self.appearance_editor
            .search
            .update(cx, |f, cx| f.set_text("", cx));
        self.overlay = Some(Overlay::FontPicker);
        self.appearance_editor.search.read(cx).focus(window);
        cx.notify();
    }
    pub(super) fn filtered_fonts(&self, cx: &gpui::App) -> Vec<String> {
        let query = self.appearance_editor.search.read(cx).text().to_lowercase();
        self.appearance_editor
            .fonts
            .iter()
            .filter(|f| f.to_lowercase().contains(&query))
            .cloned()
            .collect()
    }
    pub(super) fn choose_font(
        &mut self,
        font: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if font
            .as_ref()
            .is_some_and(|f| f != ".SystemUIFont" && !self.appearance_editor.fonts.contains(f))
        {
            return;
        }
        match self.appearance_editor.target {
            FontTarget::Interface => {
                self.appearance.interface_font = font.unwrap_or_else(|| ".SystemUIFont".into())
            }
            FontTarget::Editor => self.appearance.editor_font = font,
        };
        self.close_overlay(window, cx);
        self.mark_dirty(cx);
        cx.refresh_windows();
    }
    pub(super) fn reset_typography(&mut self, cx: &mut Context<Self>) {
        let theme = self.appearance.theme;
        self.appearance = AppearancePreferences {
            theme,
            reduced_motion: self.appearance.reduced_motion,
            transparency: self.appearance.transparency,
            ..Default::default()
        };
        self.sync_font_size_fields(cx);
        self.mark_dirty(cx);
        cx.refresh_windows();
    }
    pub(super) fn apply_render_appearance(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let light = matches!(
            window.appearance(),
            gpui::WindowAppearance::Light | gpui::WindowAppearance::VibrantLight
        );
        if theme::apply(&self.appearance, light, &self.appearance_editor.fonts) {
            window.set_background_appearance(
                if cfg!(target_os = "macos") && self.appearance.transparency {
                    gpui::WindowBackgroundAppearance::Blurred
                } else {
                    gpui::WindowBackgroundAppearance::Opaque
                },
            );
            window.set_rem_size(gpui::px(self.appearance.interface_size));
            cx.refresh_windows();
        }
    }
}
