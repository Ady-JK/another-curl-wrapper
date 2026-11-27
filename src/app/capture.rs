//! The Capture view's state and operations: start and stop the proxy, collect
//! what it records, and turn a capture back into a request. Captures live in
//! memory only and are never written to disk.

use std::io;
use std::net::SocketAddr;

use acw::capture::{CaptureEntry, CaptureServer};
use gpui::{ClipboardItem, Context, Task};
use tokio::runtime::Handle;

use super::{AcwApp, MainView};
use acw::domain::Method;

/// The port tried first; if it is taken, the system picks a free one.
const PREFERRED_PORT: u16 = 8899;
/// The oldest captures are dropped beyond this many.
const MAX_ENTRIES: usize = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum CaptureTab {
    #[default]
    Request,
    Response,
}

#[derive(Default)]
pub(super) struct CaptureState {
    pub preview: super::capture_preview::CapturePreview,
    pub revision: u64,
    pub starting: bool,
    pub addr: Option<SocketAddr>,
    /// Oldest first.
    pub entries: Vec<CaptureEntry>,
    pub selected: Option<u64>,
    /// Show secret header values instead of masking them.
    pub reveal: bool,
    pub error: Option<String>,
    pub tab: CaptureTab,
    /// The task that owns the running proxy. Dropping it stops the proxy.
    task: Option<Task<()>>,
}

impl CaptureState {
    pub fn running(&self) -> bool {
        self.addr.is_some()
    }

    pub fn selected_entry(&self) -> Option<&CaptureEntry> {
        let id = self.selected?;
        self.entries.iter().find(|entry| entry.id() == id)
    }
}

impl AcwApp {
    pub(super) fn open_capture(&mut self, cx: &mut Context<Self>) {
        self.view = MainView::Capture;
        self.method_menu_open = false;
        cx.notify();
    }

    pub(super) fn start_capture(&mut self, cx: &mut Context<Self>) {
        if self.capture.task.is_some() {
            return;
        }
        self.capture.starting = true;
        self.capture.error = None;
        let runtime = self.backend.runtime().clone();

        let task = cx.spawn(async move |this, cx| {
            let mut server = match start_server(&runtime).await {
                Ok(server) => server,
                Err(error) => {
                    this.update(cx, |this, cx| {
                        this.capture.starting = false;
                        this.capture.task = None;
                        this.capture.error = Some(format!("Could not start the proxy: {error}"));
                        cx.notify();
                    })
                    .ok();
                    return;
                }
            };

            this.update(cx, |this, cx| {
                this.capture.addr = Some(server.addr);
                this.capture.starting = false;
                cx.notify();
            })
            .ok();

            while let Some(entry) = server.entries.recv().await {
                if this
                    .update(cx, |this, cx| this.record_capture(entry, cx))
                    .is_err()
                {
                    break;
                }
            }
        });
        self.capture.task = Some(task);
        cx.notify();
    }

    pub(super) fn stop_capture(&mut self, cx: &mut Context<Self>) {
        self.capture.task = None;
        self.capture.addr = None;
        self.capture.starting = false;
        cx.notify();
    }

    fn record_capture(&mut self, entry: CaptureEntry, cx: &mut Context<Self>) {
        self.capture.entries.push(entry);
        let excess = self.capture.entries.len().saturating_sub(MAX_ENTRIES);
        self.capture.entries.drain(..excess);
        if excess > 0 {
            self.capture.revision = self.capture.revision.wrapping_add(1);
        }
        cx.notify();
    }

    pub(super) fn clear_capture(&mut self, cx: &mut Context<Self>) {
        self.capture.entries.clear();
        self.capture.preview.clear();
        self.capture.revision = self.capture.revision.wrapping_add(1);
        self.capture.selected = None;
        cx.notify();
    }

    pub(super) fn select_capture(&mut self, id: u64, cx: &mut Context<Self>) {
        self.capture.selected = Some(id);
        cx.notify();
    }

    pub(super) fn set_capture_tab(&mut self, tab: CaptureTab, cx: &mut Context<Self>) {
        self.capture.tab = tab;
        cx.notify();
    }

    pub(super) fn toggle_capture_reveal(&mut self, cx: &mut Context<Self>) {
        self.capture.reveal = !self.capture.reveal;
        cx.notify();
    }

    /// The shell line that points a program at the proxy.
    pub(super) fn capture_proxy_command(&self) -> Option<String> {
        self.capture
            .addr
            .map(|addr| format!("export http_proxy=http://{addr}"))
    }

    pub(super) fn copy_capture_proxy_command(&mut self, cx: &mut Context<Self>) {
        if let Some(command) = self.capture_proxy_command() {
            cx.write_to_clipboard(ClipboardItem::new_string(command));
            self.show_toast("Copied the proxy command", cx);
        }
    }

    /// Opens a captured exchange as a new request, ready to edit and send.
    pub(super) fn replay_capture(&mut self, id: u64, cx: &mut Context<Self>) {
        let spec = self.capture.entries.iter().find_map(|entry| match entry {
            CaptureEntry::Exchange(exchange) if exchange.id == id => exchange.to_request_spec(),
            _ => None,
        });
        let Some(spec) = spec else {
            self.show_toast("This capture cannot be replayed", cx);
            return;
        };
        let Ok(body) = String::from_utf8(spec.body.clone().unwrap_or_default()) else {
            self.show_toast("Its body is binary and cannot be edited here", cx);
            return;
        };

        let headers: Vec<(&str, &str)> = spec
            .headers
            .iter()
            .map(|header| (header.name.as_str(), header.value.as_str()))
            .collect();
        let method: Method = spec.method;
        let request = self.add_request(method, spec.url.as_str(), &headers, &body, cx);
        self.view = MainView::Requests;
        self.open_request(request, cx);
        self.show_toast("Opened the capture as a new request", cx);
    }
}

async fn start_server(runtime: &Handle) -> io::Result<CaptureServer> {
    let for_server = runtime.clone();
    runtime
        .spawn(async move {
            let preferred = SocketAddr::from(([127, 0, 0, 1], PREFERRED_PORT));
            match CaptureServer::start(&for_server, preferred).await {
                Err(error) if error.kind() == io::ErrorKind::AddrInUse => {
                    // The usual port is busy; let the system choose one.
                    CaptureServer::start(&for_server, SocketAddr::from(([127, 0, 0, 1], 0))).await
                }
                other => other,
            }
        })
        .await
        .map_err(io::Error::other)?
}
