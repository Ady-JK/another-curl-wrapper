//! Traffic capture: a local proxy that records what other programs send through it.

mod entry;
mod server;

pub use entry::{
    BODY_LIMIT, CaptureEntry, CapturedExchange, CapturedTunnel, MASK, MAX_FORWARDED_BODY,
    display_value, is_hop_by_hop, limit_body,
};
pub use server::CaptureServer;
