//! Appearance controls remain in Settings; the font chooser only lists local fonts.
use crate::{
    app::{AcwApp, appearance::FontTarget},
    ui::{
        components::{secondary_button, switch},
        icons::{Icon, icon},
        theme::{self, rgb},
    },
};
use acw::domain::appearance::ThemeMode;
use gpui::{Context, FontWeight, SharedString, div, prelude::*, px, uniform_list};
impl AcwApp {
    pub(super) fn render_appearance_settings(&self, cx: &mut Context<Self>) -> gpui::Div {
        let mut themes = div().flex().flex_wrap().gap_3();
        for (i, mode, label) in [
            (0, ThemeMode::System, "System"),
            (1, ThemeMode::Light, "Light"),
            (2, ThemeMode::Dark, "Dark"),
        ] {
            themes = themes.child(
                secondary_button(("appearance-theme", i as usize), label)
                    .h(px(46.))
                    .min_w(px(104.))
                    .justify_center()
                    .when(self.appearance.theme == mode, |s| {
                        s.border_color(rgb(theme::ACCENT)).bg(rgb(theme::BG_ACTIVE))
                    })
                    .on_click(cx.listener(move |this, _, _, cx| this.set_theme(mode, cx))),
            );
        }
        let mut body=div().flex().flex_col().gap_5().max_w(px(920.)).child(div().text_sm().text_color(rgb(theme::TEXT_MUTED)).child("Changes apply immediately and save automatically. System follows your operating system’s appearance."))
            .child(div().flex().flex_col().gap_3().child(div().text_sm().font_weight(FontWeight::MEDIUM).child("Color theme")).child(themes));
        for (target, title, description, current, _size, field) in [
            (
                FontTarget::Interface,
                "Interface font",
                "Navigation, labels and menus",
                Some(self.appearance.interface_font.clone()),
                self.appearance.interface_size,
                self.appearance_editor.interface_size.clone(),
            ),
            (
                FontTarget::Editor,
                "Editor font",
                "URLs, request fields and response bodies",
                self.appearance.editor_font.clone(),
                self.appearance.editor_size,
                self.appearance_editor.editor_size.clone(),
            ),
        ] {
            let label = current
                .as_deref()
                .map(|s| {
                    if s == ".SystemUIFont" {
                        "System UI".into()
                    } else if self.appearance_editor.fonts.iter().any(|f| f == s) {
                        s.to_owned()
                    } else {
                        format!("{s} (unavailable)")
                    }
                })
                .unwrap_or_else(|| "Platform monospace".into());
            body = body.child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .pb_4()
                    .border_b_1()
                    .border_color(rgb(theme::BORDER))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(180.))
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(div().text_sm().child(title))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(theme::TEXT_MUTED))
                                    .child(description),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_2()
                            .child(
                                secondary_button(("font-select", target as usize), label)
                                    .child(icon(Icon::ChevronDown, px(14.), theme::TEXT_DIM))
                                    .max_w(px(300.))
                                    .min_w(px(160.))
                                    .overflow_hidden()
                                    .on_click(cx.listener(move |this, _, w, cx| {
                                        this.open_font_picker(target, w, cx)
                                    })),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .rounded_md()
                                    .border_1()
                                    .border_color(rgb(theme::BORDER_STRONG))
                                    .bg(rgb(theme::BG_INPUT))
                                    .gap_1()
                                    .child(
                                        secondary_button(("font-smaller", target as usize), "−")
                                            .border_0()
                                            .bg(rgb(theme::BG_INPUT))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.adjust_font_size(target, -1., cx)
                                            })),
                                    )
                                    .child(
                                        div()
                                            .w(px(48.))
                                            .px_1()
                                            .h(px(30.))
                                            .bg(rgb(theme::BG_INPUT))
                                            .rounded_md()
                                            .child(field),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(theme::TEXT_DIM))
                                            .child("px"),
                                    )
                                    .child(
                                        secondary_button(("font-larger", target as usize), "+")
                                            .border_0()
                                            .bg(rgb(theme::BG_INPUT))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.adjust_font_size(target, 1., cx)
                                            })),
                                    ),
                            ),
                    ),
            );
        }
        for (id, title, description, enabled) in [
            (
                "reduced-motion",
                "Reduce motion",
                "Keep transitions nearly instant and progress icons still.",
                self.appearance.reduced_motion,
            ),
            (
                "transparency",
                "Translucent chrome",
                "Subtle native blur on macOS; solid chrome on other platforms.",
                self.appearance.transparency,
            ),
        ] {
            body = body.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .pb_4()
                    .border_b_1()
                    .border_color(rgb(theme::BORDER))
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(div().text_sm().child(title))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(theme::TEXT_MUTED))
                                    .child(description),
                            ),
                    )
                    .child(
                        switch(id, enabled).on_click(cx.listener(move |this, _, _, cx| {
                            if id == "reduced-motion" {
                                this.appearance.reduced_motion = !this.appearance.reduced_motion;
                            } else {
                                this.appearance.transparency = !this.appearance.transparency;
                            }
                            this.mark_dirty(cx);
                            cx.refresh_windows();
                        })),
                    ),
            );
        }
        if let Some(error) = &self.appearance_editor.error {
            body = body.child(
                div()
                    .text_sm()
                    .text_color(rgb(theme::BAD))
                    .child(error.clone()),
            );
        }
        body.child(div().flex().flex_col().gap_2().p_4().rounded_lg().bg(rgb(theme::BG_INPUT)).border_1().border_color(rgb(theme::BORDER)).child(div().text_xs().text_color(rgb(theme::TEXT_DIM)).child("Preview"))
            .child(div().font_family(theme::font_mono()).text_size(theme::editor_size()).child("GET  {{base_url}}/accounts"))
            .child(div().font_family(theme::font_mono()).text_size(theme::editor_size()).child("{ \"active\": true, \"count\": 42 }")))
            .child(div().flex().flex_wrap().gap_3()
                .child(secondary_button("reset-typography","Reset typography").border_0().on_click(cx.listener(|this,_,_,cx|this.reset_typography(cx))))
                .child(secondary_button("reset-layout","Reset layout").border_0().on_click(cx.listener(|this,_,_,cx|this.reset_layout(cx)))))
            .child(div().text_xs().text_color(rgb(theme::TEXT_DIM)).child("Fonts come from this device. Missing saved fonts use a system fallback. Drag dividers to resize; double-click to reset one."))
    }
    pub(in crate::app) fn render_font_list(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let fonts = self.filtered_fonts(cx);
        let count = fonts.len();
        #[cfg(debug_assertions)]
        self.appearance_editor.rendered_font_count.set(count);
        uniform_list(
            "installed-fonts",
            count,
            cx.processor(move |app, range: std::ops::Range<usize>, window, cx| {
                #[cfg(not(target_os = "macos"))]
                let _ = (&app, &window);
                #[cfg(target_os = "macos")]
                app.prepare_font_previews(
                    &fonts[range.start..(range.end + 8).min(fonts.len())],
                    window.scale_factor(),
                    cx,
                );
                range
                    .filter_map(|i| fonts.get(i))
                    .map(|font| {
                        let selected = font.clone();
                        div()
                            .id(SharedString::from(format!("font-{font}")))
                            .w_full()
                            .h(px(36.))
                            .px_3()
                            .flex()
                            .items_center()
                            .gap_3()
                            .cursor_pointer()
                            .hover(|s| s.bg(rgb(theme::BG_HOVER)))
                            .child(div().text_sm().flex_1().truncate().child(font.clone()))
                            .child({
                                #[cfg(target_os = "macos")]
                                {
                                    app.font_preview(font, window)
                                }
                                #[cfg(not(target_os = "macos"))]
                                {
                                    div()
                                        .font_family(font.clone())
                                        .text_size(px(16.))
                                        .child("Aa 123")
                                        .into_any_element()
                                }
                            })
                            .on_click(cx.listener(move |this, _, w, cx| {
                                this.choose_font(Some(selected.clone()), w, cx)
                            }))
                    })
                    .collect::<Vec<_>>()
            }),
        )
        .map(|s| crate::ui::scroll_audit::uniform(s, "font-picker"))
        .h(px(310.))
    }
    pub(in crate::app) fn render_font_picker(
        &self,
        window: &gpui::Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let count = self.filtered_fonts(cx).len();
        let target = self.appearance_editor.target;
        super::overlay::card(620., cx)
            .p_4()
            .gap_3()
            .child(div().text_lg().child(if target == FontTarget::Interface {
                "Interface font"
            } else {
                "Editor font"
            }))
            .child(
                div()
                    .h(px(34.))
                    .px_2()
                    .rounded_md()
                    .bg(rgb(theme::BG_INPUT))
                    .child(self.appearance_editor.search.clone()),
            )
            .child(
                secondary_button(
                    "font-default",
                    if target == FontTarget::Interface {
                        "Use system UI font"
                    } else {
                        "Use platform monospace"
                    },
                )
                .border_0()
                .on_click(cx.listener(|this, _, w, cx| this.choose_font(None, w, cx))),
            )
            .when(count == 0, |s| {
                s.child(
                    div()
                        .text_sm()
                        .text_color(rgb(theme::TEXT_DIM))
                        .child("No installed fonts match."),
                )
            })
            .child(self.scroll_region(crate::app::scroll_regions::Kind::FontList, window))
            .child(
                div().flex().justify_end().child(
                    secondary_button("font-cancel", "Cancel")
                        .on_click(cx.listener(|this, _, w, cx| this.close_overlay(w, cx))),
                ),
            )
    }
}
