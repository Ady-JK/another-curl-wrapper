//! Shared app-drawn title bar and Linux client-side resize handling.
use crate::{
    app::AcwApp,
    ui::{
        icons::{Icon, icon},
        theme::{self, rgb},
    },
};
use gpui::{Context, Div, MouseButton, WindowControlArea, div, prelude::*, px};

impl AcwApp {
    pub(in crate::app) fn render_window_controls(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(1.))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                control(
                    "window-close",
                    theme::WINDOW_CLOSE,
                    Icon::Close,
                    WindowControlArea::Close,
                )
                .on_click(cx.listener(|this, _, _, cx| this.request_quit(cx))),
            )
            .child(
                control(
                    "window-minimize",
                    theme::WINDOW_MINIMIZE,
                    Icon::WindowMinimize,
                    WindowControlArea::Min,
                )
                .on_click(|_, window, _| window.minimize_window()),
            )
            .child(
                control(
                    "window-maximize",
                    theme::WINDOW_MAXIMIZE,
                    Icon::WindowExpand,
                    WindowControlArea::Max,
                )
                .on_click(|_, window, _| crate::windowing::toggle_maximize(window)),
            )
    }
}

pub(super) fn chrome() -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .h(px(52.))
        .w_full()
        .px_3()
        .border_b_1()
        .border_color(rgb(theme::BORDER))
        .on_mouse_down(MouseButton::Left, |event, window, cx| {
            if event.click_count == 2 {
                crate::windowing::toggle_maximize(window);
            } else {
                crate::windowing::start_move(window);
            }
            cx.stop_propagation();
        })
}

fn control(
    id: &'static str,
    color: u32,
    glyph: Icon,
    area: WindowControlArea,
) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .window_control_area(area)
        .group(id)
        .size(px(24.))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .active(|s| s.opacity(0.7))
        .tooltip(move |_, cx| {
            cx.new(|_| {
                ControlTooltip(match area {
                    WindowControlArea::Close => "Close ACW",
                    WindowControlArea::Min => "Minimize",
                    _ => "Maximize / Restore",
                })
            })
            .into()
        })
        .child(
            div()
                .size(px(14.))
                .rounded_full()
                .bg(gpui::rgb(color))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    icon(glyph, px(10.), theme::WINDOW_GLYPH)
                        .opacity(0.)
                        .group_hover(id, |s| s.opacity(1.)),
                ),
        )
}

/// Only Linux needs explicit client-side resize dispatch. AppKit and Win32 keep
/// their native resize borders. Never consume editor input in the interior.
pub(in crate::app) fn resize_edge(
    window: &gpui::Window,
    position: gpui::Point<gpui::Pixels>,
) -> Option<gpui::ResizeEdge> {
    use acw::domain::layout::window::{FrameEdge as E, resize_edge};
    use gpui::{Decorations, ResizeEdge as R};
    if !cfg!(target_os = "linux") || window.is_fullscreen() || window.is_maximized() {
        return None;
    }
    let Decorations::Client { tiling } = window.window_decorations() else {
        return None;
    };
    let size = window.viewport_size();
    let edge = resize_edge(
        position.x.to_f64() as f32,
        position.y.to_f64() as f32,
        size.width.to_f64() as f32,
        size.height.to_f64() as f32,
    )?;
    let (edge, blocked) = match edge {
        E::Top => (R::Top, tiling.top),
        E::TopRight => (R::TopRight, tiling.top || tiling.right),
        E::Right => (R::Right, tiling.right),
        E::BottomRight => (R::BottomRight, tiling.bottom || tiling.right),
        E::Bottom => (R::Bottom, tiling.bottom),
        E::BottomLeft => (R::BottomLeft, tiling.bottom || tiling.left),
        E::Left => (R::Left, tiling.left),
        E::TopLeft => (R::TopLeft, tiling.top || tiling.left),
    };
    (!blocked).then_some(edge)
}

/// Cursor hitboxes are painted above content, including modal overlays, but only
/// occupy the resize border. Native backends own the drag and pointer capture.
pub(in crate::app) fn resize_handles(window: &gpui::Window) -> Vec<gpui::AnyElement> {
    use gpui::{CursorStyle as C, ResizeEdge as R};
    if !cfg!(target_os = "linux") || window.is_maximized() || window.is_fullscreen() {
        return Vec::new();
    }
    let size = window.viewport_size();
    let (w, h) = (size.width, size.height);
    [
        (
            "frame-top",
            R::Top,
            C::ResizeUpDown,
            gpui::point(w / 2., px(0.)),
        ),
        (
            "frame-right",
            R::Right,
            C::ResizeLeftRight,
            gpui::point(w - px(1.), h / 2.),
        ),
        (
            "frame-bottom",
            R::Bottom,
            C::ResizeUpDown,
            gpui::point(w / 2., h - px(1.)),
        ),
        (
            "frame-left",
            R::Left,
            C::ResizeLeftRight,
            gpui::point(px(0.), h / 2.),
        ),
        (
            "frame-top-left",
            R::TopLeft,
            C::ResizeUpLeftDownRight,
            gpui::point(px(0.), px(0.)),
        ),
        (
            "frame-top-right",
            R::TopRight,
            C::ResizeUpRightDownLeft,
            gpui::point(w - px(1.), px(0.)),
        ),
        (
            "frame-bottom-right",
            R::BottomRight,
            C::ResizeUpLeftDownRight,
            gpui::point(w - px(1.), h - px(1.)),
        ),
        (
            "frame-bottom-left",
            R::BottomLeft,
            C::ResizeUpRightDownLeft,
            gpui::point(px(0.), h - px(1.)),
        ),
    ]
    .into_iter()
    .filter_map(|(id, edge, cursor, point)| {
        resize_edge(window, point)?;
        let handle = div().id(id).absolute().cursor(cursor).occlude();
        Some(
            match edge {
                R::Top => handle.top_0().left(px(12.)).right(px(12.)).h(px(6.)),
                R::Right => handle.right_0().top(px(12.)).bottom(px(12.)).w(px(6.)),
                R::Bottom => handle.bottom_0().left(px(12.)).right(px(12.)).h(px(6.)),
                R::Left => handle.left_0().top(px(12.)).bottom(px(12.)).w(px(6.)),
                R::TopLeft => handle.top_0().left_0().size(px(12.)),
                R::TopRight => handle.top_0().right_0().size(px(12.)),
                R::BottomRight => handle.bottom_0().right_0().size(px(12.)),
                R::BottomLeft => handle.bottom_0().left_0().size(px(12.)),
            }
            .into_any_element(),
        )
    })
    .collect()
}

struct ControlTooltip(&'static str);
impl gpui::Render for ControlTooltip {
    fn render(&mut self, _: &mut gpui::Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_2()
            .py_1()
            .rounded_md()
            .bg(rgb(theme::BG_RAISED))
            .text_xs()
            .text_color(rgb(theme::TEXT))
            .child(self.0)
    }
}
