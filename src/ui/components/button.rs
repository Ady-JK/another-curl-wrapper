use crate::ui::theme::rgb;
use gpui::{Div, ElementId, FontWeight, SharedString, Stateful, div, prelude::*, px};

use crate::ui::{
    icons::{Icon, icon},
    theme,
};

/// The one filled button on a screen, such as Send. `hint` is a quiet shortcut label.
pub fn primary_button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    hint: Option<&'static str>,
) -> Stateful<Div> {
    let button = div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .gap_2()
        .h(px(36.0))
        .px_4()
        .rounded_lg()
        .bg(rgb(theme::ACCENT))
        .text_color(rgb(theme::ACCENT_TEXT))
        .text_sm()
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .hover(|style| style.bg(rgb(theme::ACCENT_HOVER)))
        .active(|style| style.opacity(0.85))
        .child(label.into());

    match hint {
        Some(hint) => button.child(div().text_xs().opacity(0.65).child(hint)),
        None => button,
    }
}

pub fn secondary_button(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .gap_2()
        .h(px(30.0))
        .px_3()
        .rounded_md()
        .bg(rgb(theme::BG_RAISED))
        .border_1()
        .border_color(rgb(theme::BORDER_STRONG))
        .text_color(rgb(theme::TEXT))
        .text_sm()
        .cursor_pointer()
        .hover(|style| style.bg(rgb(theme::BG_HOVER)))
        .active(|style| style.opacity(0.85))
        .child(label.into())
}

/// A square icon-only button.
pub fn icon_button(id: impl Into<ElementId>, glyph: Icon) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(28.0))
        .rounded_md()
        .cursor_pointer()
        .hover(|style| style.bg(rgb(theme::BG_HOVER)))
        .active(|style| style.opacity(0.8))
        .tooltip(move |_, cx| {
            cx.new(|_| {
                IconTooltip(
                    match glyph {
                        Icon::Back => "Go back",
                        Icon::Restore => "Restore project",
                        Icon::Edit => "Rename",
                        Icon::Sidebar => "Toggle sidebar",
                        Icon::RequestPane => "Toggle request pane",
                        Icon::ResponsePane => "Toggle response pane",
                        Icon::Split => "Side by side",
                        Icon::Stack => "Stacked panes",
                        Icon::Projects => "Choose project",
                        Icon::More => "More actions",
                        Icon::Gear => "App settings",
                        Icon::Plus => "Create new",
                        Icon::Close => "Close",
                        Icon::WindowMinimize => "Minimize window",
                        Icon::WindowExpand => "Maximize or restore window",
                        Icon::ChevronDown => "Expand or collapse",
                        Icon::ChevronRight => "Expand",
                        Icon::Search => "Search",
                        Icon::Copy => "Copy",
                        Icon::Trash => "Delete",
                        Icon::Check => "Apply",
                        Icon::Clock => "Recent activity",
                        Icon::File => "Open",
                        Icon::Compare => "Compare runs",
                        Icon::Capture => "Capture",
                        Icon::Send => "Send request",
                        Icon::Spinner => "In progress",
                        Icon::Alert => "Details",
                        Icon::Network => "Connection details",
                        Icon::Lock => "TLS details",
                        Icon::Folder => "Open collection",
                    }
                    .into(),
                )
            })
            .into()
        })
        .child(icon(glyph, px(15.0), theme::TEXT_MUTED))
}

struct IconTooltip(String);
impl gpui::Render for IconTooltip {
    fn render(
        &mut self,
        _: &mut gpui::Window,
        _: &mut gpui::Context<Self>,
    ) -> impl gpui::IntoElement {
        div()
            .px_2()
            .py_1()
            .rounded_md()
            .bg(rgb(theme::BG_RAISED))
            .text_color(rgb(theme::TEXT))
            .text_xs()
            .child(self.0.clone())
    }
}
