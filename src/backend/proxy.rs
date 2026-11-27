//! Which proxy, if any, a request goes through. Pure parsing and matching; the
//! actual tunnelling lives in `connect.rs`.

use std::fmt;

use url::{Host, Url};

/// An HTTP proxy. Requests to `https` targets are tunnelled with `CONNECT`.
#[derive(Clone, PartialEq, Eq)]
pub struct ProxyEndpoint {
    pub host: String,
    pub port: u16,
    /// `user:password`, sent as Basic proxy credentials.
    pub credentials: Option<String>,
}

// Never print credentials, even in debug output.
impl fmt::Debug for ProxyEndpoint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProxyEndpoint")
            .field("host", &self.host)
            .field("port", &self.port)
            .field(
                "credentials",
                &self.credentials.as_ref().map(|_| "<hidden>"),
            )
            .finish()
    }
}

const DEFAULT_PROXY_PORT: u16 = 8080;

impl ProxyEndpoint {
    /// Accepts `http://host:port`, `host:port`, and `http://user:pass@host:port`.
    pub fn parse(text: &str) -> Result<Self, String> {
        let text = text.trim();
        let with_scheme = if text.contains("://") {
            text.to_owned()
        } else {
            format!("http://{text}")
        };
        let url =
            Url::parse(&with_scheme).map_err(|error| format!("invalid proxy URL: {error}"))?;

        match url.scheme() {
            "http" => {}
            other => {
                return Err(format!(
                    "unsupported proxy type `{other}`; only HTTP proxies are supported"
                ));
            }
        }
        let host = url
            .host_str()
            .filter(|host| !host.is_empty())
            .ok_or("the proxy URL has no host")?
            .to_owned();
        let credentials = (!url.username().is_empty())
            .then(|| format!("{}:{}", url.username(), url.password().unwrap_or_default()));

        Ok(Self {
            host,
            port: url.port().unwrap_or(DEFAULT_PROXY_PORT),
            credentials,
        })
    }

    /// `host:port`, safe to show.
    pub fn address(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProxyConfig {
    pub http: Option<ProxyEndpoint>,
    pub https: Option<ProxyEndpoint>,
    /// Hosts that skip the proxy: exact names, domain suffixes, or `*`.
    pub no_proxy: Vec<String>,
}

impl ProxyConfig {
    /// One proxy for everything, as set by the user in the app.
    pub fn all(endpoint: ProxyEndpoint) -> Self {
        Self {
            http: Some(endpoint.clone()),
            https: Some(endpoint),
            no_proxy: Vec::new(),
        }
    }

    /// Reads `http_proxy`, `https_proxy`, `all_proxy`, and `no_proxy` (either case).
    /// `get` looks a variable up, so tests need not touch the real environment.
    pub fn from_env(get: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let lookup = |name: &str| {
            get(name)
                .or_else(|| get(&name.to_uppercase()))
                .filter(|value| !value.trim().is_empty())
        };
        let endpoint = |name: &str| -> Result<Option<ProxyEndpoint>, String> {
            lookup(name)
                .map(|value| {
                    ProxyEndpoint::parse(&value).map_err(|error| format!("{name}: {error}"))
                })
                .transpose()
        };

        let all = endpoint("all_proxy")?;
        Ok(Self {
            http: endpoint("http_proxy")?.or_else(|| all.clone()),
            https: endpoint("https_proxy")?.or(all),
            no_proxy: lookup("no_proxy")
                .map(|value| {
                    value
                        .split(',')
                        .map(|entry| entry.trim().to_lowercase())
                        .filter(|entry| !entry.is_empty())
                        .collect()
                })
                .unwrap_or_default(),
        })
    }

    pub fn is_empty(&self) -> bool {
        self.http.is_none() && self.https.is_none()
    }

    /// The proxy to use for `url`, if any. Loopback addresses never use a proxy.
    pub fn for_url(&self, url: &Url) -> Option<&ProxyEndpoint> {
        if self.bypasses(url) {
            return None;
        }
        match url.scheme() {
            "https" => self.https.as_ref(),
            "http" => self.http.as_ref(),
            _ => None,
        }
    }

    fn bypasses(&self, url: &Url) -> bool {
        let loopback = match url.host() {
            Some(Host::Domain(name)) => name.eq_ignore_ascii_case("localhost"),
            Some(Host::Ipv4(address)) => address.is_loopback(),
            Some(Host::Ipv6(address)) => address.is_loopback(),
            None => true,
        };
        if loopback {
            return true;
        }

        let host = url.host_str().unwrap_or_default().to_lowercase();
        self.no_proxy.iter().any(|rule| {
            let suffix = rule.trim_start_matches('.');
            rule == "*" || host == suffix || host.ends_with(&format!(".{suffix}"))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(pairs: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> {
        move |name| {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value).to_owned())
        }
    }

    fn url(text: &str) -> Url {
        Url::parse(text).expect("valid URL")
    }

    #[test]
    fn endpoints_parse_with_or_without_a_scheme() {
        let with = ProxyEndpoint::parse("http://proxy.corp:3128").expect("parses");
        let without = ProxyEndpoint::parse("proxy.corp:3128").expect("parses");
        assert_eq!(with, without);
        assert_eq!(with.address(), "proxy.corp:3128");
        assert_eq!(
            ProxyEndpoint::parse("proxy.corp").expect("parses").port,
            8080
        );
    }

    #[test]
    fn credentials_are_kept_but_never_printed() {
        let endpoint = ProxyEndpoint::parse("http://alice:s3cret@proxy:80").expect("parses");
        assert_eq!(endpoint.credentials.as_deref(), Some("alice:s3cret"));
        let printed = format!("{endpoint:?}");
        assert!(
            !printed.contains("s3cret"),
            "debug output leaked: {printed}"
        );
    }

    #[test]
    fn unsupported_proxy_types_are_refused_clearly() {
        let error = ProxyEndpoint::parse("socks5://proxy:1080").expect_err("socks is unsupported");
        assert!(error.contains("only HTTP proxies"));
        assert!(ProxyEndpoint::parse("https://proxy:443").is_err());
    }

    #[test]
    fn environment_selects_a_proxy_per_scheme() {
        let config = ProxyConfig::from_env(env(&[
            ("https_proxy", "http://secure:1"),
            ("HTTP_PROXY", "http://plain:2"),
        ]))
        .expect("valid");
        assert_eq!(
            config.for_url(&url("https://example.com/")).map(|p| p.port),
            Some(1)
        );
        assert_eq!(
            config.for_url(&url("http://example.com/")).map(|p| p.port),
            Some(2)
        );
    }

    #[test]
    fn all_proxy_is_the_fallback() {
        let config = ProxyConfig::from_env(env(&[("all_proxy", "http://any:9")])).expect("valid");
        assert_eq!(
            config.for_url(&url("https://example.com/")).map(|p| p.port),
            Some(9)
        );
        assert_eq!(
            config.for_url(&url("http://example.com/")).map(|p| p.port),
            Some(9)
        );
    }

    #[test]
    fn no_proxy_matches_names_and_suffixes() {
        let config = ProxyConfig::from_env(env(&[
            ("http_proxy", "http://p:1"),
            ("no_proxy", "internal.corp, .intra.net"),
        ]))
        .expect("valid");
        assert!(config.for_url(&url("http://internal.corp/")).is_none());
        assert!(config.for_url(&url("http://api.internal.corp/")).is_none());
        assert!(config.for_url(&url("http://a.intra.net/")).is_none());
        assert!(config.for_url(&url("http://notinternal.corp/")).is_some());
    }

    #[test]
    fn loopback_never_uses_a_proxy() {
        let config = ProxyConfig::all(ProxyEndpoint::parse("proxy:1").expect("parses"));
        assert!(config.for_url(&url("http://127.0.0.1:8080/")).is_none());
        assert!(config.for_url(&url("http://localhost/")).is_none());
        assert!(config.for_url(&url("http://[::1]/")).is_none());
        assert!(config.for_url(&url("http://example.com/")).is_some());
    }

    #[test]
    fn a_bad_environment_value_is_reported_by_name() {
        let error =
            ProxyConfig::from_env(env(&[("https_proxy", "socks5://x:1")])).expect_err("bad");
        assert!(error.starts_with("https_proxy:"), "{error}");
    }

    #[test]
    fn an_empty_environment_means_no_proxy() {
        assert!(ProxyConfig::from_env(env(&[])).expect("valid").is_empty());
    }
}
