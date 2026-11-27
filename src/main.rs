//! ACW entry point: starts the Tokio runtime, registers keys and icons, and opens
//! the window. The runtime does all network work; the UI only renders state.

mod app;
mod ui;

use acw::backend::{HyperBackend, ProxyConfig};
use gpui::{
    App, AppContext, Application, Bounds, Focusable, TitlebarOptions, WindowBounds, WindowOptions,
    px, size,
};

use crate::app::AcwApp;

fn main() {
    if let Some(argument) = std::env::args().nth(1) {
        match argument.as_str() {
            "--version" => println!("ACW {}", env!("CARGO_PKG_VERSION")),
            "--build-info" => println!(
                "{}",
                serde_json::json!({
                    "version":env!("CARGO_PKG_VERSION"),
                    "architecture":std::env::consts::ARCH,
                    "os":std::env::consts::OS,
                    "debug":cfg!(debug_assertions),
                    "development_tools":cfg!(feature="dev-lab")
                })
            ),
            "--help" | "-h" => println!(
                "ACW\n  --version     Show version\n  --build-info  Show local build metadata"
            ),
            _ => {
                eprintln!("Unknown option. Use --help for supported options.");
                std::process::exit(2);
            }
        }
        return;
    }

    // The runtime must outlive the GPUI event loop.
    let runtime = tokio::runtime::Runtime::new().expect("start the Tokio runtime");

    // Proxy settings from the environment, if any. A bad value is reported and ignored.
    let proxy = ProxyConfig::from_env(|name| std::env::var(name).ok()).unwrap_or_else(|error| {
        eprintln!("ignoring proxy settings: {error}");
        ProxyConfig::default()
    });
    let backend = HyperBackend::with_proxy(runtime.handle().clone(), proxy);

    Application::new()
        .with_assets(ui::assets::Assets)
        .run(move |cx: &mut App| {
            ui::components::text_field::bind_keys(cx);
            app::bind_keys(cx);
            cx.on_window_closed(|cx| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();

            let bounds = Bounds::centered(None, size(px(1280.0), px(820.0)), cx);
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(size(px(900.0), px(600.0))),
                    titlebar: Some(TitlebarOptions {
                        title: Some("ACW".into()),
                        appears_transparent: true,
                        traffic_light_position: if cfg!(target_os = "macos") {
                            Some(gpui::point(px(14.), px(14.)))
                        } else {
                            None
                        },
                    }),
                    ..Default::default()
                },
                move |window, cx| {
                    let view = cx.new(|cx| AcwApp::new(backend, window.window_handle(), cx));
                    view.update(cx, |_, cx| {
                        cx.observe_window_appearance(window, |_, _, cx| cx.refresh_windows())
                            .detach()
                    });
                    let weak = view.downgrade();
                    cx.on_action(move |_: &app::Quit, cx| {
                        weak.update(cx, |this, cx| this.request_quit(cx)).ok();
                    });
                    let weak = view.downgrade();
                    window.on_window_should_close(cx, move |_, cx| {
                        weak.update(cx, |this, cx| this.request_quit(cx)).ok();
                        false
                    });
                    window.focus(&view.focus_handle(cx));
                    view
                },
            )
            .expect("open the ACW window");
            cx.activate(true);
        });
}
