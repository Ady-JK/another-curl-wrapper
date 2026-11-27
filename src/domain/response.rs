use super::Header;

/// A received response, fully buffered.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ResponseSnapshot {
    pub status: u16,
    /// As reported by the HTTP library, for example `HTTP/1.1`.
    pub http_version: String,
    pub headers: Vec<Header>,
    pub body: Vec<u8>,
    /// Original encoded body bytes remain in `body`; no automatic disk writes.
    pub decoded: Option<DecodedBody>,
    /// A malformed/unsupported encoding leaves the original available for inspection.
    pub decoding_error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedBody {
    pub encoding: String,
    pub body: Vec<u8>,
    pub duration: std::time::Duration,
}

impl ResponseSnapshot {
    pub fn display_body(&self) -> &[u8] {
        self.decoded
            .as_ref()
            .map_or(&self.body, |decoded| &decoded.body)
    }
}
