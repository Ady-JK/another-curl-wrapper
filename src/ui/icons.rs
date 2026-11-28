//! Icons are small inline SVGs drawn with strokes, so there are no asset files to
//! ship. GPUI renders an SVG as a mask and colors it with the element's text color.

use crate::ui::theme::rgb;
use gpui::{Pixels, Styled, Svg, svg};

macro_rules! svg_doc {
    ($body:literal) => {
        concat!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">"#,
            $body,
            "</svg>"
        )
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Back,
    Restore,
    Edit,
    Folder,
    Projects,
    Sidebar,
    RequestPane,
    ResponsePane,
    Split,
    Stack,
    Plus,
    Close,
    ChevronDown,
    ChevronRight,
    Search,
    Copy,
    Trash,
    Check,
    Clock,
    File,
    Compare,
    More,
    Capture,
    Send,
    Spinner,
    Alert,
    Network,
    Gear,
    Lock,
    WindowMinimize,
    WindowExpand,
}

impl Icon {
    pub const ALL: [Icon; 31] = [
        Icon::Back,
        Icon::Restore,
        Icon::Edit,
        Icon::Folder,
        Icon::Projects,
        Icon::Sidebar,
        Icon::RequestPane,
        Icon::ResponsePane,
        Icon::Split,
        Icon::Stack,
        Icon::Plus,
        Icon::Close,
        Icon::ChevronDown,
        Icon::ChevronRight,
        Icon::Search,
        Icon::Copy,
        Icon::Trash,
        Icon::Check,
        Icon::Clock,
        Icon::File,
        Icon::Compare,
        Icon::More,
        Icon::Capture,
        Icon::Send,
        Icon::Spinner,
        Icon::Alert,
        Icon::Network,
        Icon::Gear,
        Icon::Lock,
        Icon::WindowMinimize,
        Icon::WindowExpand,
    ];

    /// Asset path the SVG is registered under.
    pub fn path(self) -> &'static str {
        match self {
            Self::Back => "icons/back.svg",
            Self::Restore => "icons/restore.svg",
            Self::Edit => "icons/edit.svg",
            Self::Folder => "icons/folder.svg",
            Self::Projects => "icons/projects.svg",
            Self::Sidebar => "icons/sidebar.svg",
            Self::RequestPane => "icons/request-pane.svg",
            Self::ResponsePane => "icons/response-pane.svg",
            Self::Split => "icons/split.svg",
            Self::Stack => "icons/stack.svg",

            Self::Plus => "icons/plus.svg",
            Self::Close => "icons/close.svg",
            Self::ChevronDown => "icons/chevron-down.svg",
            Self::ChevronRight => "icons/chevron-right.svg",
            Self::Search => "icons/search.svg",
            Self::Copy => "icons/copy.svg",
            Self::Trash => "icons/trash.svg",
            Self::Check => "icons/check.svg",
            Self::Clock => "icons/clock.svg",
            Self::File => "icons/file.svg",
            Self::Compare => "icons/compare.svg",
            Self::More => "icons/more.svg",
            Self::Capture => "icons/capture.svg",
            Self::Send => "icons/send.svg",
            Self::Spinner => "icons/spinner.svg",
            Self::Alert => "icons/alert.svg",
            Self::Network => "icons/network.svg",
            Self::Gear => "icons/gear.svg",
            Self::Lock => "icons/lock.svg",
            Self::WindowMinimize => "icons/window-minimize.svg",
            Self::WindowExpand => "icons/window-expand.svg",
        }
    }

    pub fn svg(self) -> &'static str {
        match self {
            Self::WindowMinimize => svg_doc!(r#"<path d="M5 12h14"/>"#),
            Self::WindowExpand => {
                svg_doc!(r#"<path d="M5 10V5h5M14 19h5v-5M5 5l6 6M19 19l-6-6"/>"#)
            }
            Self::Back => svg_doc!(r#"<path d="m12 5-7 7 7 7M5 12h15"/>"#),
            Self::Restore => svg_doc!(r#"<path d="M3 4v6h6M3 10a9 9 0 1 1 1 8M12 7v5l3 2"/>"#),
            Self::Edit => svg_doc!(r#"<path d="m4 16-1 5 5-1L20 8l-4-4zM14 6l4 4"/>"#),
            Self::Folder => svg_doc!(r#"<path d="M3 6h7l2 2h9v12H3z"/>"#),
            Self::Projects => svg_doc!(
                r#"<rect x="3" y="3" width="7" height="7" rx="1.5"/><rect x="14" y="3" width="7" height="7" rx="1.5"/><rect x="3" y="14" width="7" height="7" rx="1.5"/><rect x="14" y="14" width="7" height="7" rx="1.5"/>"#
            ),
            Self::Sidebar => {
                svg_doc!(r#"<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M9 4v16"/>"#)
            }
            Self::RequestPane => svg_doc!(
                r#"<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M12 4v16M6 8h3M6 12h3M6 16h3"/>"#
            ),
            Self::ResponsePane => svg_doc!(
                r#"<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M12 4v16M15 8h3M15 12h3M15 16h3"/>"#
            ),
            Self::Split => {
                svg_doc!(r#"<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M12 4v16"/>"#)
            }
            Self::Stack => {
                svg_doc!(r#"<rect x="3" y="4" width="18" height="16" rx="2"/><path d="M3 12h18"/>"#)
            }

            Self::Plus => svg_doc!(r#"<path d="M12 5v14M5 12h14"/>"#),
            Self::Close => svg_doc!(r#"<path d="M6 6l12 12M18 6L6 18"/>"#),
            Self::ChevronDown => svg_doc!(r#"<path d="M6 9l6 6 6-6"/>"#),
            Self::ChevronRight => svg_doc!(r#"<path d="M9 6l6 6-6 6"/>"#),
            Self::Search => {
                svg_doc!(r#"<circle cx="11" cy="11" r="6.5"/><path d="M20 20l-4.2-4.2"/>"#)
            }
            Self::Copy => svg_doc!(
                r#"<rect x="9" y="9" width="11" height="11" rx="2.5"/><path d="M5 15V7a2.5 2.5 0 0 1 2.5-2.5H15"/>"#
            ),
            Self::Trash => {
                svg_doc!(r#"<path d="M4 7h16M10 11v6M14 11v6M6 7l1 12.5h10L18 7M9 7V4.5h6V7"/>"#)
            }
            Self::Check => svg_doc!(r#"<path d="M5 12.5l4.5 4.5L19 7.5"/>"#),
            Self::Clock => {
                svg_doc!(r#"<circle cx="12" cy="12" r="8.5"/><path d="M12 7.5V12l3 2"/>"#)
            }
            Self::File => svg_doc!(r#"<path d="M7 3.5h7l4 4V20.5H7z"/><path d="M14 3.5v4h4"/>"#),
            Self::Compare => svg_doc!(
                r#"<path d="M5 8h13M14.5 4.5L18 8l-3.5 3.5M19 16H6M9.5 12.5L6 16l3.5 3.5"/>"#
            ),
            Self::More => svg_doc!(
                r#"<circle cx="6" cy="12" r="1.3" fill="black"/><circle cx="12" cy="12" r="1.3" fill="black"/><circle cx="18" cy="12" r="1.3" fill="black"/>"#
            ),
            Self::Capture => svg_doc!(
                r#"<path d="M3 8h11m-3-3 3 3-3 3M21 16H10m3-3-3 3 3 3M5 3H3v18h2M19 3h2v18h-2"/>"#
            ),
            Self::Send => svg_doc!(r#"<path d="M5 12h13M13 6.5l5.5 5.5-5.5 5.5"/>"#),
            Self::Spinner => svg_doc!(r#"<path d="M12 3.5a8.5 8.5 0 1 0 8.5 8.5"/>"#),
            Self::Alert => {
                svg_doc!(r#"<path d="M12 4l9 16H3z"/><path d="M12 10v4.5M12 17.5v.1"/>"#)
            }
            Self::Network => svg_doc!(
                r#"<circle cx="12" cy="6" r="2.2"/><circle cx="6" cy="18" r="2.2"/><circle cx="18" cy="18" r="2.2"/><path d="M12 8.2v3.3M12 11.5l-5.2 4.3M12 11.5l5.2 4.3"/>"#
            ),
            Self::Gear => svg_doc!(
                r#"<path d="m9.5 3-.6 2.2-1.7 1-2.2-.6-2.5 4.3 1.6 1.6v2l-1.6 1.6L5 19.4l2.2-.6 1.7 1 .6 2.2h5l.6-2.2 1.7-1 2.2.6 2.5-4.3-1.6-1.6v-2l1.6-1.6L19 5.6l-2.2.6-1.7-1-.6-2.2Z" transform="translate(0 -0.5) scale(1 .96)"/><circle cx="12" cy="12" r="3.4"/>"#
            ),
            Self::Lock => svg_doc!(
                r#"<rect x="5.5" y="11" width="13" height="9" rx="2"/><path d="M8.5 11V8a3.5 3.5 0 0 1 7 0v3"/>"#
            ),
        }
    }
}

/// An icon of `size` colored `color` (0xRRGGBB).
pub fn icon(icon: Icon, size: Pixels, color: u32) -> Svg {
    svg()
        .path(icon.path())
        .size(size)
        .flex_none()
        .text_color(rgb(color))
}
