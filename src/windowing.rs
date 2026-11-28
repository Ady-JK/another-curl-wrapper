//! Desktop window policy. The application draws its own controls; the window
//! manager still owns moving, resizing, minimizing and maximizing.
use acw::domain::layout::window::{minimum_size, restore_size};
use gpui::{
    App, Bounds, TitlebarOptions, Window, WindowBounds, WindowDecorations, WindowOptions, px, size,
};

#[cfg(target_os = "macos")]
#[allow(unexpected_cfgs)]
mod macos;

pub fn options(cx: &App) -> WindowOptions {
    #[cfg(target_os = "macos")]
    let display = macos::pointer_display(cx).or_else(|| cx.primary_display());
    #[cfg(not(target_os = "macos"))]
    let display = cx.primary_display();
    let screen_size = display
        .as_ref()
        .map_or(size(px(1440.), px(900.)), |d| d.bounds().size);
    let (width, height) = (
        screen_size.width.to_f64() as f32,
        screen_size.height.to_f64() as f32,
    );
    let restore = restore_size(width, height);
    let minimum = minimum_size(width, height);
    let bounds = Bounds::centered(
        display.as_ref().map(|d| d.id()),
        size(px(restore.0), px(restore.1)),
        cx,
    );
    WindowOptions {
        window_bounds: Some(WindowBounds::Maximized(bounds)),
        window_min_size: Some(size(px(minimum.0), px(minimum.1))),
        // Wayland deliberately delegates output selection to the compositor.
        display_id: if cfg!(target_os = "macos") {
            display.map(|d| d.id())
        } else {
            None
        },
        // Keep the native capabilities on macOS; hide only its standard buttons.
        titlebar: Some(TitlebarOptions {
            title: Some("ACW".into()),
            appears_transparent: true,
            ..Default::default()
        }),
        window_decorations: Some(WindowDecorations::Client),
        is_movable: true,
        is_resizable: true,
        is_minimizable: true,
        app_id: Some("acw".into()),
        ..Default::default()
    }
}

pub fn initialize(_window: &Window) {
    #[cfg(target_os = "macos")]
    macos::hide_system_buttons(_window);
}

pub fn start_move(window: &Window) {
    #[cfg(target_os = "macos")]
    macos::start_move(window);
    #[cfg(not(target_os = "macos"))]
    window.start_window_move();
}

pub fn toggle_maximize(window: &Window) {
    if window.is_fullscreen() {
        window.toggle_fullscreen();
    } else {
        window.zoom_window();
    }
}

#[cfg(all(debug_assertions, target_os = "macos"))]
pub fn system_buttons_hidden(window: &Window) -> bool {
    macos::system_buttons_hidden(window)
}

#[cfg(all(debug_assertions, target_os = "macos"))]
pub use macos::{is_minimized, restore_minimized};
