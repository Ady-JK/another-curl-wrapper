use crate::ui::theme::rgb;
use crate::{
    app::{AcwApp, app_settings::SettingsSection},
    ui::{
        components::{menu_item, primary_button, switch},
        icons::Icon,
        theme,
    },
};
use gpui::{Context, FontWeight, div, prelude::*, px};
impl AcwApp {
    pub(in crate::app) fn render_app_settings(
        &self,
        window: &gpui::Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut nav = div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(acw::domain::layout::ResizeRegion::SettingsNav.bounded(
                self.view_preferences.settings_nav_width,
                self.main_width(window),
            )))
            .gap_1()
            .bg(rgb(theme::BG_SIDEBAR))
            .p_4();
        nav = nav.child(
            div()
                .px_2()
                .pb_4()
                .text_xs()
                .text_color(rgb(theme::TEXT_DIM))
                .child("SETTINGS"),
        );
        for (id, label, section, glyph) in [
            (0, "General", SettingsSection::General, Icon::Gear),
            (3, "Appearance", SettingsSection::Appearance, Icon::Compare),
            (1, "Network", SettingsSection::Network, Icon::Network),
            (2, "About ACW", SettingsSection::About, Icon::File),
        ] {
            nav = nav.child(
                menu_item(("settings-section", id as usize), glyph, label)
                    .border_0()
                    .bg(rgb(theme::BG_SIDEBAR))
                    .h(theme::ui_size(34.))
                    .when(self.settings_section == section, |s| {
                        s.bg(rgb(theme::BG_ACTIVE))
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.settings_section = section;
                        cx.notify();
                    })),
            );
        }
        let mut content = div()
            .id("app-settings-content")
            .map(|s| crate::ui::scroll_audit::observe(s, "app-settings-content"))
            .flex()
            .flex_col()
            .gap_5()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .px_8()
            .py_6()
            .overflow_y_scroll()
            .child(div().text_xl().font_weight(FontWeight::SEMIBOLD).child(
                match self.settings_section {
                    SettingsSection::General => "General",
                    SettingsSection::Appearance => "Appearance",
                    SettingsSection::Network => "Network",
                    SettingsSection::About => "About ACW",
                },
            ));
        match self.settings_section {
            SettingsSection::Appearance => {
                content = content.child(self.render_appearance_settings(cx));
            }
            SettingsSection::General => {
                let row = |title: &'static str, description: &'static str| {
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
                                .flex()
                                .flex_col()
                                .gap_1()
                                .flex_1()
                                .min_w_0()
                                .child(div().text_sm().child(title))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(theme::TEXT_MUTED))
                                        .child(description),
                                ),
                        )
                };
                content = content
                    .child(
                        div().text_sm().text_color(rgb(theme::TEXT_MUTED)).child(
                            "These preferences apply throughout ACW and save automatically.",
                        ),
                    )
                    .child(
                        row(
                            "Keyboard shortcut hints",
                            "Show shortcut help in the footer and primary actions.",
                        )
                        .child(
                            switch("settings-hints", self.view_preferences.keyboard_hints)
                                .on_click(
                                    cx.listener(|this, _, _, cx| this.toggle_keyboard_hints(cx)),
                                ),
                        ),
                    )
                    .child(
                        row(
                            "Vim navigation",
                            "Optional navigation when a text field is not focused.",
                        )
                        .child(
                            switch("settings-vim", self.vim)
                                .on_click(cx.listener(|this, _, _, cx| this.toggle_vim(cx))),
                        ),
                    )
                    .child(
                        row(
                            "Compare previous runs",
                            "Show timing changes against the previous run.",
                        )
                        .child(
                            switch("settings-compare", self.show_compare)
                                .on_click(cx.listener(|this, _, _, cx| this.toggle_comparison(cx))),
                        ),
                    );
            }
            SettingsSection::Network => {
                content=content.child(div().text_sm().font_weight(FontWeight::SEMIBOLD).child("HTTP proxy"))
                    .child(div().text_sm().text_color(rgb(theme::TEXT_MUTED)).child("Applies to external targets. Leave blank to use proxy environment variables. Local targets always connect directly."))
                    .child(div().h(theme::input_height()).px_3().bg(rgb(theme::BG_INPUT)).rounded_md().border_1().border_color(rgb(theme::BORDER_STRONG)).child(self.proxy_field.clone()))
                    .child(primary_button("apply-app-proxy","Apply proxy",None).on_click(cx.listener(|this,_,window,cx|this.apply_proxy(window,cx))))
                    .child(div().text_sm().text_color(rgb(theme::TEXT_MUTED)).child(self.proxy_summary()))
                    .child(div().text_xs().text_color(rgb(theme::TEXT_DIM)).child("Proxy credentials stay in memory and clear when ACW closes. PAC files are not evaluated. TLS uses the operating system trust store; verification stays under each request’s settings."));
                if let Some(error) = &self.proxy_error {
                    content = content.child(
                        div()
                            .text_sm()
                            .text_color(rgb(theme::BAD))
                            .child(error.clone()),
                    );
                }
            }
            SettingsSection::About => {
                content=content.child(div().text_base().child(format!("ACW {}",env!("CARGO_PKG_VERSION"))))
                    .child(div().text_sm().text_color(rgb(theme::TEXT_MUTED)).child(format!("Native {} app · {} · {}",std::env::consts::OS,std::env::consts::ARCH,if cfg!(feature="dev-lab") {"Development tools enabled"} else {"Release workspace"})))
                    .child(div().text_sm().child("Your saved requests stay on this device. Network traffic starts when you send a request or enable Capture."))
                    .child(div().text_sm().text_color(rgb(theme::TEXT_MUTED)).child("Secrets are removed from workspace saves and collection exports. Responses and captures stay in memory unless you explicitly export a response."));
                if let Some(store) = &self.store {
                    content = content.child(
                        div()
                            .text_xs()
                            .text_color(rgb(theme::TEXT_DIM))
                            .child(format!("Workspace: {}", store.path().display())),
                    );
                }
            }
        }
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .bg(rgb(theme::BG_PANEL))
            .child(nav)
            .child(self.render_resize_handle(
                "settings-nav-resize",
                acw::domain::layout::ResizeRegion::SettingsNav,
                self.main_width(window),
                true,
                false,
                cx,
            ))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .flex()
                    .justify_center()
                    .child(content.max_w(px(1040.))),
            )
    }
}
