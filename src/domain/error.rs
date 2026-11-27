use std::fmt;

/// Why a request produced no response.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunError {
    Timeout,
    /// The host name could not be resolved.
    Dns(String),
    /// The TCP connection could not be made.
    Connect(String),
    /// The TLS handshake or certificate check failed.
    Tls(String),
    /// The proxy refused or could not tunnel the request.
    Proxy(String),
    BodyTooLarge {
        limit: usize,
        decoded: bool,
    },
    Failed(String),
}

impl fmt::Display for RunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Timeout => f.write_str("request timed out"),
            Self::Dns(detail) => write!(f, "could not resolve the host: {detail}"),
            Self::Connect(detail) => write!(f, "could not connect: {detail}"),
            Self::Tls(detail) => write!(f, "TLS failed: {detail}"),
            Self::Proxy(detail) => write!(f, "proxy failed: {detail}"),
            Self::BodyTooLarge { limit, decoded } => write!(
                f,
                "{} response body exceeded the {limit}-byte limit",
                if *decoded { "decoded" } else { "received" }
            ),
            Self::Failed(detail) => write!(f, "request failed: {detail}"),
        }
    }
}
