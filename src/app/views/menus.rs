//! Anchored, pointer-friendly menus. Dialogs remain for editing values.
use crate::ui::theme::rgb;
use crate::{
    app::{
        AcwApp,
        organization::{OrganizationMode as Mode, Target},
        overlay::Overlay,
        removal::RemovalTarget,
    },
    ui::{
        components::{menu_item, menu_separator},
        icons::Icon,
        theme,
    },
};
use gpui::{Context, MouseButton, Window, div, prelude::*, px};
impl AcwApp {
    pub(in crate::app) fn render_floating_menu(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let mut menu = div()
            .id("floating-menu-card")
            .map(|s| crate::ui::scroll_audit::observe(s, "floating-menu-card"))
            .flex()
            .flex_col()
            .w(px(244.))
            .max_h(px(400.))
            .overflow_y_scroll()
            .p_1()
            .rounded_lg()
            .bg(rgb(theme::BG_RAISED))
            .border_1()
            .border_color(rgb(theme::BORDER_STRONG))
            .shadow_lg()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|_, _, _, cx| cx.stop_propagation()),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|_, _, _, cx| cx.stop_propagation()),
            );
        match self.overlay {
            Some(Overlay::BodyMode(id)) => {
                for (index, mode) in acw::domain::body::BodyMode::ALL.into_iter().enumerate() {
                    let selected = self
                        .draft(id)
                        .is_some_and(|d| d.body_editor.settings.mode == mode);
                    menu = menu.child(
                        menu_item(
                            ("body-mode", index),
                            if selected { Icon::Check } else { Icon::File },
                            mode.label(),
                        )
                        .on_click(cx.listener(move |this, _, w, cx| {
                            this.set_body_mode(id, mode, cx);
                            this.close_overlay(w, cx);
                        })),
                    );
                }
            }
            Some(Overlay::BodyPartKind(id, row)) => {
                for (index, kind) in [
                    acw::domain::body::PartKind::Text,
                    acw::domain::body::PartKind::File,
                ]
                .into_iter()
                .enumerate()
                {
                    menu = menu.child(
                        menu_item(
                            ("body-kind", index),
                            Icon::File,
                            if index == 0 { "Text" } else { "File…" },
                        )
                        .on_click(cx.listener(move |this, _, w, cx| {
                            this.set_body_part_kind(id, row, kind, w, cx)
                        })),
                    );
                }
            }

            Some(Overlay::TabMenu) => {
                menu = self.render_tab_actions(menu, cx);
            }

            Some(Overlay::Organization)
                if matches!(self.organization.mode, Mode::ProjectMenu(_)) =>
            {
                menu = self.render_project_actions(menu, cx);
            }
            Some(Overlay::Organization) => {
                let Mode::Menu(target) = &self.organization.mode else {
                    unreachable!()
                };
                menu = menu.child(
                    div()
                        .px_2()
                        .py_1()
                        .text_xs()
                        .text_color(rgb(theme::TEXT_DIM))
                        .overflow_hidden()
                        .text_ellipsis()
                        .whitespace_nowrap()
                        .child(self.target_label(target, cx)),
                );
                if *target == Target::Root {
                    menu = menu.child(
                        menu_item("menu-new-request", Icon::Plus, "New request").on_click(
                            cx.listener(|this, _, window, cx| this.new_request(window, cx)),
                        ),
                    );
                } else {
                    let t = target.clone();
                    menu = menu.child(menu_item("menu-rename", Icon::Edit, "Rename…").on_click(
                        cx.listener(move |this, _, window, cx| {
                            this.organize(Mode::Rename(t.clone()), window, cx)
                        }),
                    ));
                    let t = target.clone();
                    menu = menu.child(
                        menu_item("menu-duplicate", Icon::Copy, "Duplicate").on_click(cx.listener(
                            move |this, _, window, cx| match &t {
                                Target::Request(id) => this.duplicate_request(*id, window, cx),
                                Target::Folder(id) => this.duplicate_folder(id.clone(), window, cx),
                                _ => {}
                            },
                        )),
                    );
                    let t = target.clone();
                    menu = menu.child(
                        menu_item("menu-move", Icon::ChevronRight, "Move to…").on_click(
                            cx.listener(move |this, _, window, cx| {
                                this.organize(Mode::Move(t.clone()), window, cx)
                            }),
                        ),
                    );
                }
                if let Target::Folder(id) = target {
                    if let Ok(Some(root)) = acw::domain::collection_root(&self.folders, Some(id)) {
                        let root = root.to_owned();
                        menu = menu.child(menu_separator()).child(
                            menu_item(
                                "menu-collection-settings",
                                Icon::Gear,
                                "Collection settings…",
                            )
                            .on_click(cx.listener(
                                move |this, _, w, cx| {
                                    this.open_scope_settings(
                                        crate::app::scoped_auth::ScopeTarget::Collection(
                                            root.clone(),
                                        ),
                                        w,
                                        cx,
                                    )
                                },
                            )),
                        );
                    }
                }
                if !matches!(target, Target::Request(_)) {
                    let parent = match target {
                        Target::Folder(id) => Some(id.clone()),
                        _ => None,
                    };
                    let new_parent = parent.clone();
                    if parent.is_some() {
                        menu = menu.child(
                            menu_item("menu-new-here", Icon::Plus, "New request here").on_click(
                                cx.listener(move |this, _, window, cx| {
                                    this.new_request_in_folder(new_parent.clone(), window, cx)
                                }),
                            ),
                        );
                    }
                    menu = menu
                        .child(
                            menu_item(
                                "menu-new-folder",
                                Icon::Folder,
                                if *target == Target::Root {
                                    "New collection…"
                                } else {
                                    "New folder…"
                                },
                            )
                            .on_click(cx.listener(
                                move |this, _, window, cx| {
                                    this.organize(Mode::NewFolder(parent.clone()), window, cx)
                                },
                            )),
                        )
                        .child(menu_separator());
                    if *target == Target::Root {
                        menu = menu
                            .child(
                                menu_item("menu-import-curl", Icon::File, "Import cURL…").on_click(
                                    cx.listener(|this, _, window, cx| {
                                        this.open_curl_import(window, cx)
                                    }),
                                ),
                            )
                            .child(
                                menu_item(
                                    "menu-import-collection",
                                    Icon::File,
                                    "Import collection…",
                                )
                                .on_click(cx.listener(
                                    |this, _, window, cx| this.import_collection(window, cx),
                                )),
                            );
                    }
                    let scope = match target {
                        Target::Folder(id) => Some(id.clone()),
                        _ => None,
                    };
                    menu = menu.child(
                        menu_item("menu-export-collection", Icon::File, "Export collection…")
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.export_collection(scope.clone(), window, cx)
                            })),
                    );
                }
                if *target != Target::Root {
                    let t = target.clone();
                    let label = if matches!(target, Target::Folder(_)) {
                        if let Target::Folder(id) = target {
                            if self
                                .folders
                                .iter()
                                .any(|f| &f.id == id && f.parent.is_none())
                            {
                                "Delete collection…"
                            } else {
                                "Delete folder…"
                            }
                        } else {
                            unreachable!()
                        }
                    } else {
                        "Delete request…"
                    };
                    menu = menu.child(menu_separator()).child(
                        menu_item("menu-remove", Icon::Trash, label)
                            .text_color(rgb(theme::BAD))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.organize(
                                    Mode::ConfirmRemoval(RemovalTarget::Item(t.clone())),
                                    window,
                                    cx,
                                )
                            })),
                    );
                }
                if !self.organization_undo.is_empty() {
                    menu = menu.child(menu_separator()).child(
                        menu_item("menu-undo", Icon::Compare, "Undo last change").on_click(
                            cx.listener(|this, _, window, cx| {
                                this.close_overlay(window, cx);
                                this.undo_organization(cx);
                            }),
                        ),
                    );
                }
            }
            Some(Overlay::EnvironmentPicker) => {
                let count = self.environments.len() + 1;
                let list = gpui::uniform_list(
                    "environment-picker-list",
                    count,
                    cx.processor(|this, range: std::ops::Range<usize>, _, cx| {
                        range
                            .map(|index| {
                                let selected = if index == 0 {
                                    this.active_environment.is_none()
                                } else {
                                    this.active_environment == Some(index - 1)
                                };
                                let label = if index == 0 {
                                    "No environment".to_owned()
                                } else {
                                    this.environments[index - 1].name.clone()
                                };
                                menu_item(
                                    ("environment-pick", index),
                                    if selected { Icon::Check } else { Icon::File },
                                    label,
                                )
                                .on_click(cx.listener(
                                    move |this, _, window, cx| {
                                        this.activate_environment(index.checked_sub(1), window, cx)
                                    },
                                ))
                            })
                            .collect::<Vec<_>>()
                    }),
                )
                .map(|list| crate::ui::scroll_audit::uniform(list, "environment-picker-list"))
                .h(px((count as f32 * 30.).min(280.)));
                menu = menu.child(list).child(menu_separator()).child(
                    menu_item("environment-manage", Icon::Gear, "Manage environments…").on_click(
                        cx.listener(|this, _, window, cx| this.open_environments(window, cx)),
                    ),
                );
            }
            Some(Overlay::Actions) => {
                if let Some(id) = &self.projects.active {
                    let id = id.clone();
                    menu = menu
                        .child(
                            menu_item("actions-project", Icon::Folder, "Project actions…")
                                .on_click(cx.listener(move |this, _, w, cx| {
                                    this.organize(Mode::ProjectMenu(id.clone()), w, cx)
                                })),
                        )
                        .child(menu_separator());
                }
                menu = menu
                    .child(
                        menu_item("actions-reopen", Icon::File, "Reopen closed tab").on_click(
                            cx.listener(|this, _, w, cx| {
                                this.close_overlay(w, cx);
                                this.reopen_tab(cx);
                            }),
                        ),
                    )
                    .child(menu_separator());
                menu = menu
                    .child(
                        menu_item("actions-new", Icon::Plus, "New request").on_click(
                            cx.listener(|this, _, window, cx| this.new_request(window, cx)),
                        ),
                    )
                    .child(
                        menu_item("actions-curl", Icon::File, "Import cURL…").on_click(
                            cx.listener(|this, _, window, cx| this.open_curl_import(window, cx)),
                        ),
                    )
                    .child(
                        menu_item("actions-import", Icon::File, "Import collection…").on_click(
                            cx.listener(|this, _, window, cx| this.import_collection(window, cx)),
                        ),
                    )
                    .child(
                        menu_item("actions-export", Icon::File, "Export collection…").on_click(
                            cx.listener(|this, _, window, cx| {
                                this.export_collection(None, window, cx)
                            }),
                        ),
                    )
                    .child(menu_separator())
                    .child(
                        menu_item("actions-settings", Icon::Gear, "App settings").on_click(
                            cx.listener(|this, _, window, cx| this.open_settings(window, cx)),
                        ),
                    )
                    .child(
                        menu_item("actions-palette", Icon::Search, "All commands…").on_click(
                            cx.listener(|this, _, window, cx| this.open_palette(window, cx)),
                        ),
                    );
            }
            _ => {}
        }
        let width = window.viewport_size().width.to_f64() as f32;
        let height = window.viewport_size().height.to_f64() as f32;
        let x = self.menu_anchor.0.min((width - 252.).max(8.)).max(8.);
        let menu_height = match self.overlay {
            Some(Overlay::Actions) | Some(Overlay::TabMenu) => 390.,
            Some(Overlay::EnvironmentPicker) => {
                (self.environments.len() as f32 * 30. + 80.).min(330.)
            }
            _ => {
                if matches!(
                    self.organization.mode,
                    Mode::Menu(Target::Root) | Mode::Menu(Target::Folder(_))
                ) {
                    310.
                } else {
                    210.
                }
            }
        };
        let y = self
            .menu_anchor
            .1
            .min((height - menu_height - 8.).max(8.))
            .max(8.);
        div()
            .id("floating-menu-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| this.close_overlay(window, cx)),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, _, window, cx| this.close_overlay(window, cx)),
            )
            .child(div().absolute().left(px(x)).top(px(y)).child(menu))
            .into_any_element()
    }
}
