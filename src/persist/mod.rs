//! Saving the workspace between sessions, without ever writing a secret.

mod body;
mod migrate;
mod redact;
pub use migrate::{read_legacy_workspace, remove_legacy_examples};
mod store;
mod workspace;

pub use redact::{is_secret_name, redact_body, redact_header_value, redact_url};
pub use store::{Loaded, Store};
pub use workspace::{FORMAT_VERSION, SavedAuth, SavedRequest, SavedRow, SavedWorkspace};
#[cfg(test)]
mod scoped_auth_tests;

mod scoped_auth;
pub use scoped_auth::SavedScopedAuth;

#[cfg(test)]
mod body_tests;
