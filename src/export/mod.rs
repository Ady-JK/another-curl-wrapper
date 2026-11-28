//! Interchange formats for requests.

mod body;
mod curl;
pub use body::save_body;

pub use curl::{to_curl, try_to_curl};
