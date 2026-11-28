//! Native, worker-thread preview rasterization; no GPUI font-system lock.
#[cfg(target_os = "macos")]
mod mac;
#[cfg(target_os = "macos")]
pub(crate) use mac::render;
