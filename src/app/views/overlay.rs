use crate::ui::theme::{rgb, rgba};

use gpui::{
    Animation, AnimationExt, AnyElement, Context, MouseButton, div, ease_out_quint, prelude::*, px,
};

use crate::app::AcwApp;
use crate::app::overlay::Overlay;
use crate::ui::{
    components::{chip, kbd},
    icons::{Icon, icon},
    theme,
};

/// Rows of the palette shown at once.
const PALETTE_ROWS: usize = 9;

impl AcwApp {
    /// The dimmed backdrop and the card of whichever overlay is open.
    pub(in crate::app) fn render_overlay(
        &self,
        window: &gpui::Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let overlay = self.overlay?;
        if matches!(
            overlay,
            Overlay::Actions
                | Overlay::EnvironmentPicker
                | Overlay::TabMenu
                | Overlay::BodyMode(_)
                | Overlay::BodyPartKind(_, _)
        ) || (overlay == Overlay::Organization
            && matches!(
                self.organization.mode,
                crate::app::organization::OrganizationMode::Menu(_)
                    | crate::app::organization::OrganizationMode::ProjectMenu(_)
            ))
        {
            return Some(self.render_floating_menu(window, cx));
        }
        let card = match overlay {
            Overlay::Actions
            | Overlay::EnvironmentPicker
            | Overlay::TabMenu
            | Overlay::BodyMode(_)
            | Overlay::BodyPartKind(_, _) => unreachable!(),
            Overlay::ScopeSettings => self.render_scope_settings(cx).into_any_element(),
            Overlay::Organization => self.render_organization_card(cx).into_any_element(),
            Overlay::FontPicker => self.render_font_picker(window, cx).into_any_element(),
            Overlay::Collection => self.render_collection_card(cx).into_any_element(),
            Overlay::Palette => self.render_palette_card(cx).into_any_element(),
            Overlay::CurlImport => self.render_curl_import_card(cx).into_any_element(),
            Overlay::Environments => self.render_environments_card(cx).into_any_element(),
        };

        Some(
            div()
                .id("overlay")
                .absolute()
                .inset_0()
                .flex()
                .justify_center()
                .when(overlay == Overlay::Palette, |s| {
                    s.items_start().pt(px(
                        (window.viewport_size().height.to_f64() as f32 - 580.).clamp(20., 90.)
                    ))
                })
                .when(overlay != Overlay::Palette, |s| s.items_center().py_5())
                .bg(rgba(0x0000_0088))
                .occlude()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| this.close_overlay(window, cx)),
                )
                .child(
                    div()
                        .relative()
                        .w_full()
                        .flex()
                        .justify_center()
                        .child(card)
                        .with_animation(
                            ("dialog-entry", self.overlay_generation),
                            Animation::new(theme::motion_duration(180))
                                .with_easing(ease_out_quint()),
                            |s, t| {
                                s.top(px(if theme::reduced_motion() {
                                    0.
                                } else {
                                    (1. - t) * 8.
                                }))
                            },
                        ),
                )
                .with_animation(
                    ("overlay", self.overlay_generation),
                    Animation::new(theme::motion_duration(140)).with_easing(ease_out_quint()),
                    |backdrop, progress| backdrop.opacity(progress),
                )
                .into_any_element(),
        )
    }

    fn render_palette_card(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let commands = self.visible_commands(cx);
        let selected = self.palette_selected.min(commands.len().saturating_sub(1));
        let count = commands.len();
        let stamp =
            crate::app::virtual_lists::hash(commands.iter().map(|c| &c.title).collect::<Vec<_>>());
        let state = self
            .lists
            .state("command-palette", stamp, count, 560., 0, || {
                vec![None; count]
            });
        if self.palette_scroll_focus.get() != Some((stamp, selected)) {
            state.scroll_to_reveal_item(selected);
            self.palette_scroll_focus.set(Some((stamp, selected)));
        }
        let mut list = div().flex().flex_col().min_h_0().p_2();
        if count > 0 {
            list = list.child(
                gpui::list(
                    state,
                    cx.processor(move |_this, index: usize, _, cx| {
                        let command = &commands[index];
                        let action = command.action.clone();
                        let highlighted = index == selected;

                        div()
                            .id(("palette-item", index))
                            .w_full()
                            .flex()
                            .items_center()
                            .gap_3()
                            .h(px(34.0))
                            .px_3()
                            .rounded_md()
                            .cursor_pointer()
                            .text_sm()
                            .when(highlighted, |row| row.bg(rgb(theme::BG_ACTIVE)))
                            .when(!highlighted, |row| {
                                row.hover(|style| style.bg(rgb(theme::BG_HOVER)))
                            })
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .child(command.title.clone()),
                            )
                            .children(command.tag.map(chip))
                            .children(command.hint.map(kbd))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.run_command(action.clone(), window, cx)
                            }))
                            .mb_1()
                            .into_any_element()
                    }),
                )
                .h(px(count.min(PALETTE_ROWS) as f32 * 38.)),
            );
        }
        if count == 0 {
            list = list.child(
                div()
                    .px_3()
                    .py_3()
                    .text_sm()
                    .text_color(rgb(theme::TEXT_MUTED))
                    .child("No matching commands"),
            );
        }

        card(560.0, cx)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .h(px(48.0))
                    .px_4()
                    .border_b_1()
                    .border_color(rgb(theme::BORDER))
                    .child(icon(Icon::Search, px(15.0), theme::TEXT_DIM))
                    .child(div().flex_1().min_w_0().child(self.palette_query.clone())),
            )
            .child(list)
            .child(
                div()
                    .px_4()
                    .py_2()
                    .border_t_1()
                    .border_color(rgb(theme::BORDER))
                    .text_xs()
                    .text_color(rgb(theme::TEXT_DIM))
                    .child("↑↓ to move · ↵ to run · esc to close"),
            )
    }
}

/// The raised card both overlays use. Clicks on it do not reach the backdrop.
pub(super) fn card(width: f32, cx: &mut Context<AcwApp>) -> gpui::Div {
    div()
        .w(px(width))
        .max_w(gpui::relative(0.95))
        .h_auto()
        .max_h(px(560.0))
        .flex()
        .flex_col()
        .rounded_xl()
        .bg(rgb(theme::BG_RAISED))
        .border_1()
        .border_color(rgb(theme::BORDER_STRONG))
        .shadow_lg()
        .overflow_hidden()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|_, _, _, cx| cx.stop_propagation()),
        )
}
