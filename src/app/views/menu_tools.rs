//! Focused project and tab menus share the same anchored menu surface.
use crate::{
    app::{
        AcwApp,
        organization::{OrganizationMode as Mode, Target},
        removal::RemovalTarget,
    },
    ui::{
        components::{menu_item, menu_separator},
        icons::Icon,
        theme::{self, rgb},
    },
};
use gpui::{Context, Div, Stateful, prelude::*};
impl AcwApp {
    pub(super) fn render_tab_actions(
        &self,
        mut menu: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        if let Some(id) = self
            .tab_menu_target
            .filter(|id| self.open_tabs.contains(id))
        {
            menu = menu.child(menu_item("tab-close", Icon::Close, "Close tab").on_click(
                cx.listener(move |this, _, w, cx| {
                    this.close_tab(id, cx);
                    this.close_overlay(w, cx);
                }),
            ));
            for (index, label, scope) in [
                (
                    0,
                    "Close other tabs",
                    acw::domain::tab_tools::CloseTabs::Others,
                ),
                (
                    1,
                    "Close tabs to the right",
                    acw::domain::tab_tools::CloseTabs::Right,
                ),
                (
                    2,
                    "Close all request tabs",
                    acw::domain::tab_tools::CloseTabs::All,
                ),
            ] {
                menu = menu.child(
                    menu_item(("tab-close-group", index as usize), Icon::Close, label).on_click(
                        cx.listener(move |this, _, w, cx| {
                            this.close_tab_group(id, scope, cx);
                            this.close_overlay(w, cx);
                        }),
                    ),
                );
            }
            menu = menu
                .child(menu_separator())
                .child(
                    menu_item("tab-duplicate", Icon::Copy, "Duplicate request").on_click(
                        cx.listener(move |this, _, w, cx| this.duplicate_request(id, w, cx)),
                    ),
                )
                .child(menu_separator())
                .child(
                    menu_item("tab-delete", Icon::Trash, "Delete request…")
                        .text_color(rgb(theme::BAD))
                        .on_click(cx.listener(move |this, _, w, cx| {
                            this.organize(
                                Mode::ConfirmRemoval(RemovalTarget::Item(Target::Request(id))),
                                w,
                                cx,
                            )
                        })),
                );
        }
        menu = menu.child(
            menu_item("tab-reopen", Icon::File, "Reopen closed tab").on_click(cx.listener(
                |this, _, w, cx| {
                    this.close_overlay(w, cx);
                    this.reopen_tab(cx);
                },
            )),
        );
        menu
    }
    pub(super) fn render_project_actions(
        &self,
        mut menu: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let Mode::ProjectMenu(id) = &self.organization.mode else {
            unreachable!()
        };
        let settings = id.clone();
        let rename = id.clone();
        let trash = id.clone();
        menu = menu
            .child(
                menu_item("project-menu-settings", Icon::Gear, "Project settings…").on_click(
                    cx.listener(move |this, _, w, cx| {
                        this.open_project_settings(settings.clone(), w, cx)
                    }),
                ),
            )
            .child(menu_separator())
            .child(
                menu_item("project-menu-rename", Icon::Edit, "Rename project…").on_click(
                    cx.listener(move |this, _, w, cx| {
                        this.organize(Mode::ProjectName(Some(rename.clone())), w, cx)
                    }),
                ),
            )
            .child(menu_separator())
            .child(
                menu_item("project-menu-trash", Icon::Trash, "Move to Trash…")
                    .text_color(rgb(theme::BAD))
                    .on_click(cx.listener(move |this, _, w, cx| {
                        this.organize(
                            Mode::ConfirmRemoval(RemovalTarget::Project(trash.clone())),
                            w,
                            cx,
                        )
                    })),
            )
            .child(menu_separator())
            .child(
                menu_item("project-menu-view-trash", Icon::Trash, "View project Trash")
                    .on_click(cx.listener(|this, _, w, cx| this.show_project_trash(w, cx))),
            );

        menu
    }
}
