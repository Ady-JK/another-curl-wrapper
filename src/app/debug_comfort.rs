//! Debug-only native controller checks, using disposable application data.
use super::{AcwApp, app_settings::SettingsSection, appearance::FontTarget};
use crate::ui::theme;
use acw::domain::{appearance::ThemeMode, layout::ResizeRegion};
use gpui::{Context, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, point, px};
impl AcwApp {
    pub(super) fn debug_comfort_step(
        &mut self,
        name: &str,
        arg: &str,
        cx: &mut Context<Self>,
    ) -> bool {
        match name {
            "theme" => self.set_theme(
                match arg {
                    "light" => ThemeMode::Light,
                    "system" => ThemeMode::System,
                    _ => ThemeMode::Dark,
                },
                cx,
            ),
            "themecheck" => self.with_window(cx, |this, w, _cx| {
                let system = matches!(
                    w.appearance(),
                    gpui::WindowAppearance::Light | gpui::WindowAppearance::VibrantLight
                );
                assert_eq!(theme::is_light(), this.appearance.theme.is_light(system));
                eprintln!("ACW_LIVE_THEME_OK");
            }),
            "showappearance" => self.with_window(cx, |this, w, cx| {
                this.open_settings(w, cx);
                this.settings_section = SettingsSection::Appearance;
                cx.notify();
            }),
            "fontpending" => self.with_window(cx, |this, w, cx| {
                this.appearance_editor
                    .editor_size
                    .update(cx, |f, cx| f.set_text("19", cx));
                this.appearance_editor.editor_size.read(cx).focus(w);
            }),
            "fonttyped" => self.with_window(cx, |this, w, cx| {
                this.appearance_editor
                    .editor_size
                    .update(cx, |f, cx| f.set_text("19", cx));
                this.appearance_editor.editor_size.read(cx).focus(w);
            }),
            "fontblur" => self.with_window(cx, |this, w, cx| {
                w.focus(&this.focus_handle);
                // Occluded native test windows may not deliver an OS blur. Exercise
                // the same field event subscription, without claiming physical focus QA.
                this.appearance_editor.editor_size.update(cx, |_, cx| {
                    cx.emit(crate::ui::components::text_field::TextFieldEvent::Blurred);
                });
            }),
            "fonttypedcheck" => {
                assert_eq!(self.appearance.editor_size, 19.);
                self.appearance_editor
                    .editor_size
                    .update(cx, |f, cx| f.set_text("20", cx));
                self.adjust_font_size(FontTarget::Editor, 1., cx);
                assert_eq!(self.appearance.editor_size, 21.);
                self.set_font_size(FontTarget::Editor, 18., cx);
                eprintln!("ACW_TYPED_FONT_SIZE_AND_STEPPER_OK");
            }
            "fontcheck" => self.with_window(cx, |this, w, cx| {
                let before: Vec<_> = this
                    .requests
                    .iter()
                    .map(|d| {
                        (
                            d.stable_id.clone(),
                            d.url.read(cx).text().to_owned(),
                            d.body.read(cx).text().to_owned(),
                            d.auth.token.read(cx).text().to_owned(),
                        )
                    })
                    .collect();
                let old = this.appearance.editor_size;
                this.set_font_size(FontTarget::Editor, f32::NAN, cx);
                assert_eq!(this.appearance.editor_size, old);
                assert!(this.appearance_editor.error.is_some());
                this.set_font_size(FontTarget::Interface, 18., cx);
                this.set_font_size(FontTarget::Editor, 18., cx);
                this.open_font_picker(FontTarget::Editor, w, cx);
                let font = this
                    .appearance_editor
                    .fonts
                    .iter()
                    .find(|f| f.as_str() == theme::FONT_MONO)
                    .cloned()
                    .unwrap_or_else(|| ".SystemUIFont".into());
                this.appearance_editor
                    .search
                    .update(cx, |f, cx| f.set_text(&font, cx));
                assert!(this.filtered_fonts(cx).contains(&font));
                this.choose_font(Some(font), w, cx);
                let after: Vec<_> = this
                    .requests
                    .iter()
                    .map(|d| {
                        (
                            d.stable_id.clone(),
                            d.url.read(cx).text().to_owned(),
                            d.body.read(cx).text().to_owned(),
                            d.auth.token.read(cx).text().to_owned(),
                        )
                    })
                    .collect();
                assert!(before == after, "Appearance changed request drafts");
                eprintln!("ACW_LIVE_FONTS_PRESERVE_DRAFTS_OK");
            }),
            "resizecheck" => self.with_window(cx, |this, w, cx| {
                let appearance = this.appearance.clone();
                this.reset_layout(cx);
                assert_eq!(this.appearance, appearance);
                for region in [
                    ResizeRegion::Sidebar,
                    ResizeRegion::RequestWidth,
                    ResizeRegion::RequestHeight,
                    ResizeRegion::CaptureWidth,
                    ResizeRegion::CaptureHeight,
                    ResizeRegion::SettingsNav,
                    ResizeRegion::History,
                    ResizeRegion::KeyValue,
                    ResizeRegion::ResponseKeys,
                ] {
                    let event = MouseDownEvent {
                        position: point(px(40.), px(40.)),
                        button: MouseButton::Left,
                        click_count: 1,
                        ..Default::default()
                    };
                    this.begin_resize(region, 800., true, false, &event, cx);
                    assert!(this.drag.is_some());
                    this.drag_splitter(
                        &MouseMoveEvent {
                            position: point(px(110.), px(110.)),
                            pressed_button: Some(MouseButton::Left),
                            ..Default::default()
                        },
                        w,
                        cx,
                    );
                    this.end_drag(&MouseUpEvent::default(), w, cx);
                    assert!(this.drag.is_none());
                }
                assert_eq!(this.view_preferences.sidebar_width, 326.);
                assert_eq!(this.view_preferences.capture_width, 510.);
                assert_eq!(this.view_preferences.settings_nav_width, 240.);
                let event = MouseDownEvent {
                    click_count: 2,
                    ..Default::default()
                };
                this.begin_resize(ResizeRegion::Sidebar, 800., true, false, &event, cx);
                assert_eq!(this.view_preferences.sidebar_width, 256.);
                this.view_preferences.sidebar_width = 326.;
                this.mark_dirty(cx);
                eprintln!("ACW_REGION_RESIZE_RESET_OK");
            }),
            "comfortrestore" => {
                assert_eq!(self.appearance.theme, ThemeMode::Light);
                assert_eq!(self.appearance.editor_size, 18.);
                assert_eq!(self.appearance.interface_size, 18.);
                assert_eq!(self.view_preferences.sidebar_width, 326.);
                assert_eq!(self.view_preferences.capture_width, 510.);
                assert_eq!(self.view_preferences.settings_nav_width, 240.);
                eprintln!("ACW_APPEARANCE_LAYOUT_RESTART_OK");
            }
            _ => return false,
        }
        true
    }
}
