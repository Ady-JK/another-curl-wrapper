//! Import request descriptions as data. Never executes a command or reads a file.

mod curl;
mod shell;

pub use curl::{ImportedRequest, from_curl};
