//! Colors and fonts used across the UI. The palette follows the approved designer
//! mockup: a calm graphite base, warm neutral emphasis, and green/amber/red for meaning.

use acw::domain::Method;

pub const FONT_MONO: &str = if cfg!(target_os = "windows") {
    "Consolas"
} else if cfg!(target_os = "linux") {
    "DejaVu Sans Mono"
} else {
    "Menlo"
};

// Surfaces, darkest to lightest.
pub const BG_WINDOW: u32 = 0x14161a;
pub const BG_SIDEBAR: u32 = 0x171a1f;
pub const BG_PANEL: u32 = 0x1a1d23;
pub const BG_INPUT: u32 = 0x1e2128;
pub const BG_RAISED: u32 = 0x232730;
pub const BG_HOVER: u32 = 0x262a33;
pub const BG_ACTIVE: u32 = 0x2b303a;

pub const BORDER: u32 = 0x262a32;
pub const BORDER_STRONG: u32 = 0x353a45;

// Text.
pub const TEXT: u32 = 0xe6e8ec;
pub const TEXT_MUTED: u32 = 0xa4acb7;
pub const TEXT_DIM: u32 = 0x8b929d;

// Accent, used for the primary action and the active tab.
pub const ACCENT: u32 = 0xd6d3ca;
pub const ACCENT_HOVER: u32 = 0xe7e5df;
pub const ACCENT_TEXT: u32 = 0x1c1c1a;

// Meaning.
pub const GOOD: u32 = 0x5ed88c;
pub const GOOD_SOFT: u32 = 0x1c3326;
pub const WARN: u32 = 0xf0c36d;
pub const BAD: u32 = 0xf0716a;
pub const BAD_SOFT: u32 = 0x3a2023;
pub const INFO: u32 = 0x6fa8f7;

// App-owned window controls keep their recognizable colors in either theme.
pub const WINDOW_CLOSE: u32 = 0xff5f57;
pub const WINDOW_MINIMIZE: u32 = 0xfebc2e;
pub const WINDOW_MAXIMIZE: u32 = 0x28c840;
pub const WINDOW_GLYPH: u32 = 0x302b25;

// Timeline phases.
pub const PHASE_DNS: u32 = 0x5aa9f7;
/// Tints (RRGGBBAA) for lines of the response body that match a search.
pub const FIND_LINE: u32 = 0xd6d3ca26;
pub const FIND_CURRENT: u32 = 0xd6d3ca5a;
pub const PHASE_TCP: u32 = 0x44c4c4;
pub const PHASE_TLS: u32 = 0xe6a55a;
pub const PHASE_WAIT: u32 = 0xd6d3ca;
pub const PHASE_DOWNLOAD: u32 = 0x5ed88c;

// JSON syntax.
pub const JSON_KEY: u32 = 0x7fb1ef;
pub const JSON_STRING: u32 = 0xf09a7c;
pub const JSON_NUMBER: u32 = 0xe8d27a;
pub const JSON_LITERAL: u32 = 0x7cc7f5;
pub const JSON_PUNCT: u32 = 0x8b949f;

/// Translucent accent for text selection (RRGGBBAA).
pub const SELECTION: u32 = 0xd6d3ca55;

pub fn method_color(method: Method) -> u32 {
    match method {
        Method::Get => GOOD,
        Method::Post => WARN,
        Method::Put => INFO,
        Method::Patch => ACCENT,
        Method::Delete => BAD,
        Method::Head => GOOD,
        Method::Options => INFO,
    }
}

pub fn status_color(status: u16) -> u32 {
    match status {
        200..=299 => GOOD,
        300..=399 => INFO,
        400..=499 => WARN,
        500..=599 => BAD,
        _ => TEXT_MUTED,
    }
}

pub use super::appearance::{
    apply, chrome_background, editor_line_height, editor_size, font_mono, font_revision, font_ui,
    input_height, motion_duration, reduced_motion, rgb, rgba, ui_size,
};

pub(super) fn light_color(value: u32) -> u32 {
    match value {
        BG_WINDOW => 0xf4f5f3,
        BG_SIDEBAR => 0xf0f2f1,
        BG_PANEL => 0xfdfdfb,
        BG_INPUT => 0xffffff,
        BG_RAISED => 0xffffff,
        BG_HOVER => 0xe9edf0,
        BG_ACTIVE => 0xe1e7eb,
        BORDER => 0xdde2e5,
        BORDER_STRONG => 0xb7c1c9,
        TEXT => 0x26313a,
        TEXT_MUTED => 0x52626e,
        TEXT_DIM => 0x5d6a74,
        ACCENT => 0x353e45,
        ACCENT_HOVER => 0x4a565f,
        ACCENT_TEXT => 0xffffff,
        GOOD => 0x237049,
        GOOD_SOFT => 0xe4f1e8,
        WARN => 0x8a5c0a,
        BAD => 0xb4353d,
        BAD_SOFT => 0xf9e7e9,
        INFO => 0x2e629c,
        PHASE_DNS => 0x3475b2,
        PHASE_TCP => 0x167978,
        PHASE_TLS => 0x9a642b,
        JSON_KEY => 0x295c83,
        JSON_STRING => 0x9a4f30,
        JSON_NUMBER => 0x7f6112,
        JSON_LITERAL => 0x316d87,
        JSON_PUNCT => 0x5d6a74,
        _ => value,
    }
}

pub(super) fn light_rgba(value: u32) -> u32 {
    match value {
        FIND_LINE => 0x587ba51c,
        FIND_CURRENT => 0x587ba53d,
        SELECTION => 0x587ba54d,
        _ => value,
    }
}

#[cfg(debug_assertions)]
pub use super::appearance::is_light;
