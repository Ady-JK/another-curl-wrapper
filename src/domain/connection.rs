use std::net::SocketAddr;

/// What is known about the connection a request used.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConnectionInfo {
    /// The connection came from the pool, so this request did no DNS, TCP, or TLS work.
    pub reused: bool,
    pub remote_addr: Option<SocketAddr>,
    /// `host:port` of the proxy the request went through, if any.
    pub proxy: Option<String>,
    pub tls: Option<TlsInfo>,
}

/// The TLS session of an HTTPS connection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TlsInfo {
    /// For example `TLS 1.3`.
    pub version: String,
    /// For example `TLS13_AES_256_GCM_SHA384`.
    pub cipher: String,
    /// The application protocol agreed with the server: `h2` or `http/1.1`.
    pub alpn: Option<String>,
    /// False when the request chose to skip certificate verification.
    pub verified: bool,
    /// Certificates as sent by the server, leaf first.
    pub chain: Vec<CertInfo>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CertInfo {
    pub subject: String,
    pub issuer: String,
    /// Unix seconds.
    pub not_before: i64,
    /// Unix seconds.
    pub not_after: i64,
    pub dns_names: Vec<String>,
}

const SECONDS_PER_DAY: i64 = 86_400;

impl CertInfo {
    pub fn is_self_signed(&self) -> bool {
        self.subject == self.issuer
    }

    /// Whole days until the certificate expires; negative once it has.
    pub fn days_until_expiry(&self, now_unix: i64) -> i64 {
        (self.not_after - now_unix).div_euclid(SECONDS_PER_DAY)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cert(subject: &str, issuer: &str, not_after: i64) -> CertInfo {
        CertInfo {
            subject: subject.to_owned(),
            issuer: issuer.to_owned(),
            not_before: 0,
            not_after,
            dns_names: Vec::new(),
        }
    }

    #[test]
    fn a_certificate_issued_by_itself_is_self_signed() {
        assert!(cert("CN=a", "CN=a", 0).is_self_signed());
        assert!(!cert("CN=a", "CN=ca", 0).is_self_signed());
    }

    #[test]
    fn expiry_counts_whole_days_and_goes_negative_after() {
        let now = 1_000_000;
        assert_eq!(
            cert("a", "b", now + 10 * SECONDS_PER_DAY).days_until_expiry(now),
            10
        );
        assert_eq!(
            cert("a", "b", now + 10 * SECONDS_PER_DAY - 1).days_until_expiry(now),
            9
        );
        assert_eq!(cert("a", "b", now - 1).days_until_expiry(now), -1);
    }
}
