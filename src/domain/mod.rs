//! Application-independent model of one HTTP interaction.
//!
//! Nothing in this module knows about GPUI, hyper, or any other transport.

mod auth;
pub mod body;
mod compare;
mod connection;
mod environment;
mod error;
mod header;
mod history;
mod key_value;
mod label;
pub mod layout;
pub mod organization;
mod query;
mod redirect;
mod redirect_flow;
mod request;
mod request_template;
mod request_url;
mod response;
mod run;
mod status;
mod target;
mod timeline;

pub use auth::{ApiKeyPlacement, Auth, AuthKind};
pub use compare::{Comparison, Verdict, compare};
pub use connection::{CertInfo, ConnectionInfo, TlsInfo};
pub use environment::{
    Environment, Resolver, Variable, valid_variable_name, validate_environment, variable_reference,
};
pub use error::RunError;
pub use header::Header;
pub use history::{HISTORY_BODY_BUDGET, HISTORY_LIMIT, HistoryEntry, RunHistory};
pub use key_value::{KeyValueRow, enabled_headers};
pub use label::request_path;
pub use query::{apply_query_rows, merge_url_query, query_rows};
pub use redirect::{
    MAX_REDIRECTS, NextHop, Redirect, RedirectError, RedirectInspection, RedirectTarget, classify,
    inspect_redirect, is_redirect_status, resolve_location,
};
pub use request::{
    DEFAULT_RESPONSE_BODY_LIMIT, DEFAULT_TIMEOUT, Method, RequestSpec, parse_response_limit,
    parse_timeout,
};
pub use request_template::RequestTemplate;
pub use request_url::parse_request_url;
pub use response::{DecodedBody, ResponseSnapshot};
pub use run::{RequestRun, RunOutcome, Timings};
pub use status::reason_phrase;
pub use target::is_local_target;
pub use timeline::{Phase, PhaseKind, PhaseState, phases};

pub mod appearance;
#[cfg(test)]
mod redirect_flow_tests;
pub mod tab_tools;

pub use redirect_flow::{FlowStop, FlowTarget, RedirectFlow, RedirectStep};
#[cfg(test)]
mod scoped_auth_tests;

mod scoped_auth;
pub use scoped_auth::{AuthOrigin, EffectiveAuth, ScopedAuth, collection_root};
