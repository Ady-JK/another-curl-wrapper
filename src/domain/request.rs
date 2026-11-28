use std::fmt;
use std::time::Duration;

use ::url::Url;

use super::Header;

pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);
pub const DEFAULT_RESPONSE_BODY_LIMIT: usize = 256 * 1024 * 1024;

pub fn parse_response_limit(text: &str) -> Result<usize, String> {
    text.trim()
        .parse::<usize>()
        .ok()
        .filter(|mib| *mib > 0)
        .and_then(|mib| mib.checked_mul(1024 * 1024))
        .filter(|bytes| *bytes <= isize::MAX as usize)
        .ok_or_else(|| "Response body limit must be a positive whole number of MiB.".into())
}
const MAX_TIMEOUT_SECONDS: f64 = 300.0;
const MIN_TIMEOUT_SECONDS: f64 = 0.1;

/// Reads a timeout typed in seconds, for example `30` or `2.5`.
pub fn parse_timeout(text: &str) -> Result<Duration, String> {
    let message = format!(
        "Timeout must be a number of seconds between {MIN_TIMEOUT_SECONDS} and {MAX_TIMEOUT_SECONDS}."
    );
    let seconds: f64 = text.trim().parse().map_err(|_| message.clone())?;
    if !seconds.is_finite() || !(MIN_TIMEOUT_SECONDS..=MAX_TIMEOUT_SECONDS).contains(&seconds) {
        return Err(message);
    }
    Ok(Duration::from_secs_f64(seconds))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
    Put,
    Patch,
    Delete,
    Head,
    Options,
}

impl Method {
    pub const ALL: [Method; 7] = [
        Method::Get,
        Method::Post,
        Method::Put,
        Method::Patch,
        Method::Delete,
        Method::Head,
        Method::Options,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Post => "POST",
            Self::Put => "PUT",
            Self::Patch => "PATCH",
            Self::Delete => "DELETE",
            Self::Head => "HEAD",
            Self::Options => "OPTIONS",
        }
    }

    /// The method named `text` (any case), if ACW supports it.
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|method| method.as_str().eq_ignore_ascii_case(text))
    }

    /// Whether the body editor applies to this method.
    pub fn allows_body(self) -> bool {
        !matches!(self, Self::Head)
    }
}

impl fmt::Display for Method {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Everything needed to send one request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestSpec {
    pub method: Method,
    pub url: Url,
    pub headers: Vec<Header>,
    pub body: Option<Vec<u8>>,
    /// Session-only binary/multipart body; mutually exclusive with inline bytes.
    pub upload: Option<super::body::UploadSpec>,
    pub timeout: Duration,
    /// Check the server certificate. Turning this off is for investigating
    /// servers with self-signed or otherwise untrusted certificates.
    pub verify_tls: bool,
    /// Maximum bytes for the received body and, separately, its decoded form.
    pub response_body_limit: usize,
}

impl RequestSpec {
    pub fn get(url: Url) -> Self {
        Self {
            method: Method::Get,
            url,
            headers: Vec::new(),
            body: None,
            upload: None,
            timeout: DEFAULT_TIMEOUT,
            verify_tls: true,
            response_body_limit: DEFAULT_RESPONSE_BODY_LIMIT,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn method_names_are_uppercase() {
        let names: Vec<&str> = Method::ALL.iter().map(|method| method.as_str()).collect();
        assert_eq!(
            names,
            vec!["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS"]
        );
    }

    #[test]
    fn explicit_get_bodies_are_supported_but_head_has_no_body_editor() {
        assert!(Method::Get.allows_body());
        assert!(!Method::Head.allows_body());
        assert!(Method::Post.allows_body());
        assert!(Method::Delete.allows_body());
        assert!(Method::Options.allows_body());
    }

    #[test]
    fn timeouts_parse_in_seconds_within_limits() {
        assert_eq!(parse_timeout("30"), Ok(Duration::from_secs(30)));
        assert_eq!(parse_timeout(" 2.5 "), Ok(Duration::from_millis(2500)));
        assert_eq!(parse_timeout("300"), Ok(Duration::from_secs(300)));
        for bad in ["", "abc", "0", "0.05", "301", "-5", "NaN", "inf", "1e9"] {
            assert!(parse_timeout(bad).is_err(), "{bad:?} should be refused");
        }
    }

    #[test]
    fn methods_parse_in_any_case_and_unknown_ones_do_not() {
        assert_eq!(Method::parse("get"), Some(Method::Get));
        assert_eq!(Method::parse("Options"), Some(Method::Options));
        assert_eq!(Method::parse("TRACE"), None);
        assert_eq!(Method::parse(""), None);
    }

    #[test]
    fn every_method_round_trips_through_its_name() {
        for method in Method::ALL {
            assert_eq!(Method::parse(method.as_str()), Some(method));
        }
    }

    #[test]
    fn response_limits_use_whole_mib_and_reject_zero_or_overflow() {
        assert_eq!(
            parse_response_limit("256").unwrap(),
            DEFAULT_RESPONSE_BODY_LIMIT
        );
        assert_eq!(parse_response_limit(" 1 ").unwrap(), 1024 * 1024);
        for invalid in ["0", "-1", "1.5", "", "NaN", "18446744073709551615"] {
            assert!(parse_response_limit(invalid).is_err());
        }
    }
}
