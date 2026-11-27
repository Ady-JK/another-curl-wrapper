//! What the capture proxy records, and how a recording becomes a request again.

use std::time::Duration;

use url::Url;

use crate::domain::{DEFAULT_TIMEOUT, Header, Method, RequestSpec};
use crate::persist::is_secret_name;

/// Bodies are kept up to this size for display and replay.
pub const BODY_LIMIT: usize = 1024 * 1024;
/// Largest request body the proxy will forward.
pub const MAX_FORWARDED_BODY: usize = 16 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaptureEntry {
    /// A plain-HTTP request and its response, in full.
    Exchange(CapturedExchange),
    /// An HTTPS tunnel. Its content is encrypted, so only the size and time are known.
    Tunnel(CapturedTunnel),
}

impl CaptureEntry {
    pub fn id(&self) -> u64 {
        match self {
            Self::Exchange(exchange) => exchange.id,
            Self::Tunnel(tunnel) => tunnel.id,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapturedExchange {
    pub id: u64,
    pub method: String,
    pub url: String,
    pub request_headers: Vec<Header>,
    pub request_body: Vec<u8>,
    pub request_body_truncated: bool,
    /// `None` when the server could not be reached.
    pub status: Option<u16>,
    pub response_headers: Vec<Header>,
    pub response_body: Vec<u8>,
    pub response_body_truncated: bool,
    pub duration: Duration,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapturedTunnel {
    pub id: u64,
    pub host: String,
    pub port: u16,
    /// Bytes from the client to the server.
    pub bytes_up: u64,
    /// Bytes from the server to the client.
    pub bytes_down: u64,
    pub duration: Duration,
    pub error: Option<String>,
}

impl CapturedExchange {
    /// Host and port part of the URL, for listing.
    pub fn host(&self) -> String {
        Url::parse(&self.url)
            .ok()
            .and_then(|url| {
                url.host_str().map(|host| match url.port() {
                    Some(port) => format!("{host}:{port}"),
                    None => host.to_owned(),
                })
            })
            .unwrap_or_default()
    }

    /// Whether the exchange can be sent again faithfully: its method is one ACW
    /// supports and its body was not cut for storage.
    pub fn is_replayable(&self) -> bool {
        Method::parse(&self.method).is_some() && !self.request_body_truncated
    }

    /// The request as a `RequestSpec`, without the headers that only made sense
    /// between the client and the proxy.
    pub fn to_request_spec(&self) -> Option<RequestSpec> {
        if !self.is_replayable() {
            return None;
        }
        let mut spec = RequestSpec::get(Url::parse(&self.url).ok()?);
        spec.method = Method::parse(&self.method)?;
        spec.timeout = DEFAULT_TIMEOUT;
        spec.headers = self
            .request_headers
            .iter()
            .filter(|header| !is_hop_by_hop(&header.name))
            .cloned()
            .collect();
        spec.body = (!self.request_body.is_empty()).then(|| self.request_body.clone());
        Some(spec)
    }
}

/// Headers that describe one connection, not the message, and are never forwarded.
pub fn is_hop_by_hop(name: &str) -> bool {
    [
        "connection",
        "proxy-connection",
        "keep-alive",
        "te",
        "trailer",
        "transfer-encoding",
        "upgrade",
        "proxy-authorization",
        "proxy-authenticate",
    ]
    .iter()
    .any(|hop| name.eq_ignore_ascii_case(hop))
}

/// The placeholder shown instead of a secret header value until the user asks to see it.
pub const MASK: &str = "••••••••";

/// `value`, or `MASK` when `name` marks it as a secret and `reveal` is off.
pub fn display_value(name: &str, value: &str, reveal: bool) -> String {
    if !reveal && is_secret_name(name) {
        MASK.to_owned()
    } else {
        value.to_owned()
    }
}

/// Cuts `bytes` to `BODY_LIMIT`, reporting whether anything was cut.
pub fn limit_body(bytes: &[u8]) -> (Vec<u8>, bool) {
    if bytes.len() > BODY_LIMIT {
        (bytes[..BODY_LIMIT].to_vec(), true)
    } else {
        (bytes.to_vec(), false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn header(name: &str, value: &str) -> Header {
        Header {
            name: name.to_owned(),
            value: value.to_owned(),
        }
    }

    fn exchange() -> CapturedExchange {
        CapturedExchange {
            id: 1,
            method: "POST".to_owned(),
            url: "http://api.test:8080/orders?x=1".to_owned(),
            request_headers: vec![
                header("Content-Type", "application/json"),
                header("Proxy-Connection", "keep-alive"),
                header("Authorization", "Bearer t"),
            ],
            request_body: b"{}".to_vec(),
            request_body_truncated: false,
            status: Some(201),
            response_headers: Vec::new(),
            response_body: Vec::new(),
            response_body_truncated: false,
            duration: Duration::from_millis(5),
            error: None,
        }
    }

    #[test]
    fn a_capture_becomes_a_request_without_proxy_only_headers() {
        let spec = exchange().to_request_spec().expect("replayable");
        assert_eq!(spec.method, Method::Post);
        assert_eq!(spec.url.as_str(), "http://api.test:8080/orders?x=1");
        assert_eq!(spec.body.as_deref(), Some(b"{}".as_slice()));
        let names: Vec<&str> = spec.headers.iter().map(|h| h.name.as_str()).collect();
        assert_eq!(names, vec!["Content-Type", "Authorization"]);
    }

    #[test]
    fn a_truncated_body_or_unknown_method_cannot_be_replayed() {
        let mut cut = exchange();
        cut.request_body_truncated = true;
        assert!(!cut.is_replayable() && cut.to_request_spec().is_none());

        let mut odd = exchange();
        odd.method = "TRACE".to_owned();
        assert!(odd.to_request_spec().is_none());
    }

    #[test]
    fn the_host_includes_a_non_default_port() {
        assert_eq!(exchange().host(), "api.test:8080");
        let mut plain = exchange();
        plain.url = "http://api.test/".to_owned();
        assert_eq!(plain.host(), "api.test");
    }

    #[test]
    fn hop_by_hop_headers_are_recognized_in_any_case() {
        for name in [
            "Connection",
            "proxy-authorization",
            "Transfer-Encoding",
            "TE",
        ] {
            assert!(is_hop_by_hop(name), "{name}");
        }
        assert!(!is_hop_by_hop("Content-Type"));
        assert!(!is_hop_by_hop("Authorization"));
    }

    #[test]
    fn secret_values_are_masked_until_revealed() {
        assert_eq!(display_value("Authorization", "Bearer t", false), MASK);
        assert_eq!(display_value("Authorization", "Bearer t", true), "Bearer t");
        assert_eq!(display_value("Accept", "*/*", false), "*/*");
    }

    #[test]
    fn bodies_over_the_limit_are_cut_and_flagged() {
        let big = vec![b'x'; BODY_LIMIT + 5];
        let (kept, cut) = limit_body(&big);
        assert_eq!(kept.len(), BODY_LIMIT);
        assert!(cut);
        assert_eq!(limit_body(b"small"), (b"small".to_vec(), false));
    }
}
