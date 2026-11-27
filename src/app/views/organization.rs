use super::overlay::card;
use crate::{
    app::{AcwApp, organization::OrganizationMode as Mode},
    ui::{
        components::{icon_button, menu_item, primary_button, secondary_button},
        icons::{Icon, icon},
        theme::{self, rgb},
    },
};
use gpui::{Context, FontWeight, div, prelude::*, px};
impl AcwApp {
    pub(in crate::app) fn render_organization_card(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        if let Mode::ConfirmRemoval(target) = &self.organization.mode {
            return self.render_removal_card(target, cx).into_any_element();
        }
        if let Mode::Move(target) = &self.organization.mode {
            let mut body = div()
                .id("organization-body")
                .map(|s| crate::ui::scroll_audit::observe(s, "organization-body"))
                .flex()
                .flex_col()
                .gap_1()
                .p_3()
                .overflow_y_scroll()
                .child(
                    div()
                        .px_2()
                        .py_2()
                        .text_base()
                        .font_weight(FontWeight::MEDIUM)
                        .child(format!("Move {}", self.target_label(target, cx))),
                );
            for (index, (parent, label)) in std::iter::once((None, "Collections".to_owned()))
                .chain(self.folders.iter().map(|f| {
                    (
                        Some(f.id.clone()),
                        acw::domain::organization::folder_path(&self.folders, Some(&f.id)),
                    )
                }))
                .enumerate()
            {
                if !self.can_move(target, parent.as_deref()) {
                    continue;
                }
                let target = target.clone();
                body = body.child(
                    menu_item(("org-destination", index), Icon::Folder, label).on_click(
                        cx.listener(move |this, _, w, cx| {
                            this.move_target(target.clone(), parent.clone(), w, cx)
                        }),
                    ),
                );
            }
            return card(480., cx)
                .child(body)
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .p_3()
                        .border_t_1()
                        .border_color(rgb(theme::BORDER))
                        .child(
                            secondary_button("org-close", "Cancel")
                                .on_click(cx.listener(|this, _, w, cx| this.close_overlay(w, cx))),
                        ),
                )
                .into_any_element();
        }
        let (title, description, label, action, glyph) = match &self.organization.mode {
            Mode::ProjectName(None) => (
                "New project",
                "Keep related collections and requests together.",
                "Project name",
                "Create project",
                Icon::Projects,
            ),
            Mode::ProjectName(Some(_)) => (
                "Rename project",
                "Choose a clear name for this workspace.",
                "Project name",
                "Save changes",
                Icon::Edit,
            ),
            Mode::NewFolder(None) => (
                "New collection",
                "A home for related HTTP requests.",
                "Collection name",
                "Create collection",
                Icon::Folder,
            ),
            Mode::NewFolder(Some(_)) => (
                "New folder",
                "Organize requests within this collection.",
                "Folder name",
                "Create folder",
                Icon::Folder,
            ),
            Mode::Rename(_) => (
                "Rename",
                "Give this item a name you recognize.",
                "Name",
                "Save changes",
                Icon::Edit,
            ),
            _ => unreachable!("menus use the anchored renderer"),
        };
        card(500., cx)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_5()
                    .p_6()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(
                                div()
                                    .size(px(38.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded_lg()
                                    .bg(rgb(theme::BG_ACTIVE))
                                    .child(icon(glyph, px(22.), theme::TEXT_MUTED)),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .text_xl()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(title),
                            )
                            .child(
                                icon_button("org-dismiss", Icon::Close).on_click(
                                    cx.listener(|this, _, w, cx| this.close_overlay(w, cx)),
                                ),
                            ),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(rgb(theme::TEXT_MUTED))
                            .child(description),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(rgb(theme::TEXT_MUTED))
                                    .child(label),
                            )
                            .child(
                                div()
                                    .h(theme::input_height())
                                    .px_3()
                                    .bg(rgb(theme::BG_INPUT))
                                    .rounded_lg()
                                    .border_1()
                                    .border_color(rgb(theme::BORDER_STRONG))
                                    .child(self.organization.name.clone()),
                            ),
                    )
                    .when(
                        matches!(self.organization.mode, Mode::ProjectName(None)),
                        |s| {
                            s.child(
                                div()
                                    .text_xs()
                                    .text_color(rgb(theme::TEXT_DIM))
                                    .child("Starts empty. Add collections whenever you are ready."),
                            )
                        },
                    )
                    .children(
                        self.organization
                            .error
                            .as_ref()
                            .map(|e| div().text_sm().text_color(rgb(theme::BAD)).child(e.clone())),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap_3()
                    .px_6()
                    .py_4()
                    .border_t_1()
                    .border_color(rgb(theme::BORDER))
                    .child(
                        secondary_button("org-close", "Cancel")
                            .h(px(36.))
                            .on_click(cx.listener(|this, _, w, cx| this.close_overlay(w, cx))),
                    )
                    .child(primary_button("org-save", action, None).on_click(
                        cx.listener(|this, _, w, cx| this.apply_organization_name(w, cx)),
                    )),
            )
            .into_any_element()
    }
}
