//! Presentation helpers that turn response bodies into readable text.

mod body;
mod date;
mod json;
mod search;
mod units;

pub use date::utc_date;
pub use search::{LineMatch, find, step as step_match};

pub use units::{format_delta_ms, format_duration, format_size};

pub use body::{
    BodyKind, BodyPresentation, MAX_DISPLAY_BYTES, line_for_display, present, present_raw,
};

pub use json::{MAX_PRETTY_BYTES, Segment, TokenKind, highlight_line, pretty};

mod request_json;
pub use request_json::format_request_json;
mod flow;

pub use flow::flow_url_preview;

#[cfg(test)]
mod document_tests;

mod document;
pub use document::{DocumentIndex, DocumentRow, IndexError, MAX_ROW_BYTES};

mod indexed_body;
pub use indexed_body::{IndexedBody, present_shared};

mod document_search;
pub use document_search::{BodyMatches, MAX_BODY_MATCHES};

#[cfg(test)]
mod indexed_tests;

mod source_search;

pub mod authoring;

mod authoring_xml;
pub use authoring_xml::highlight_xml_line;
