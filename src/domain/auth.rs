//! Authentication a request can carry, turned into the header or query parameter
//! it stands for when the request is sent. Secrets are kept out of `Debug` output.

use std::fmt;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;

use super::{Header, RequestSpec};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthKind {
    None,
    Basic,
    Bearer,
    ApiKey,
}

impl AuthKind {
    pub const ALL: [AuthKind; 4] = [Self::None, Self::Basic, Self::Bearer, Self::ApiKey];

    pub fn label(self) -> &'static str {
        match self {
            Self::None => "None",
            Self::Basic => "Basic",
            Self::Bearer => "Bearer token",
            Self::ApiKey => "API key",
        }
    }

    /// The stable name used in saved files.
    pub fn key(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Basic => "basic",
            Self::Bearer => "bearer",
            Self::ApiKey => "apikey",
        }
    }

    /// The kind saved under `key`; anything unrecognized is `None`.
    pub fn from_key(key: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|kind| kind.key() == key)
            .unwrap_or(Self::None)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApiKeyPlacement {
    Header,
    Query,
}

impl ApiKeyPlacement {
    pub fn key(self) -> &'static str {
        match self {
            Self::Header => "header",
            Self::Query => "query",
        }
    }

    pub fn from_key(key: &str) -> Self {
        if key == "query" {
            Self::Query
        } else {
            Self::Header
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub enum Auth {
    None,
    Basic {
        username: String,
        password: String,
    },
    Bearer {
        token: String,
    },
    ApiKey {
        name: String,
        value: String,
        placement: ApiKeyPlacement,
    },
}

// Credentials never appear in logs or test failure output.
impl fmt::Debug for Auth {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::None => f.write_str("Auth::None"),
            Self::Basic { username, .. } => write!(f, "Auth::Basic({username}, <hidden>)"),
            Self::Bearer { .. } => f.write_str("Auth::Bearer(<hidden>)"),
            Self::ApiKey {
                name, placement, ..
            } => write!(f, "Auth::ApiKey({name}, {placement:?}, <hidden>)"),
        }
    }
}

impl Default for Auth {
    fn default() -> Self {
        Self::None
    }
}

impl Auth {
    pub fn kind(&self) -> AuthKind {
        match self {
            Self::None => AuthKind::None,
            Self::Basic { .. } => AuthKind::Basic,
            Self::Bearer { .. } => AuthKind::Bearer,
            Self::ApiKey { .. } => AuthKind::ApiKey,
        }
    }

    /// Adds this authentication to `spec`. It replaces a header or query parameter
    /// of the same name that is already there, so the Auth tab always wins over a
    /// hand-typed `Authorization` header. Incomplete credentials add nothing.
    pub fn apply(&self, spec: &mut RequestSpec) {
        match self {
            Self::None => {}
            Self::Basic { username, password } => {
                if username.is_empty() && password.is_empty() {
                    return;
                }
                let encoded = STANDARD.encode(format!("{username}:{password}"));
                set_header(spec, "Authorization", format!("Basic {encoded}"));
            }
            Self::Bearer { token } => {
                let token = token.trim();
                if !token.is_empty() {
                    set_header(spec, "Authorization", format!("Bearer {token}"));
                }
            }
            Self::ApiKey {
                name,
                value,
                placement,
            } => {
                let name = name.trim();
                if name.is_empty() || value.is_empty() {
                    return;
                }
                match placement {
                    ApiKeyPlacement::Header => set_header(spec, name, value.clone()),
                    ApiKeyPlacement::Query => set_query(spec, name, value),
                }
            }
        }
    }
}

fn set_header(spec: &mut RequestSpec, name: &str, value: String) {
    spec.headers
        .retain(|header| !header.name.eq_ignore_ascii_case(name));
    spec.headers.push(Header {
        name: name.to_owned(),
        value,
    });
}

fn set_query(spec: &mut RequestSpec, name: &str, value: &str) {
    let kept: Vec<(String, String)> = spec
        .url
        .query_pairs()
        .filter(|(key, _)| key != name)
        .map(|(key, value)| (key.into_owned(), value.into_owned()))
        .collect();

    let mut pairs = spec.url.query_pairs_mut();
    pairs.clear();
    pairs.extend_pairs(kept);
    pairs.append_pair(name, value);
}

#[cfg(test)]
mod tests {
    use super::*;
    use url::Url;

    fn spec(url: &str) -> RequestSpec {
        RequestSpec::get(Url::parse(url).expect("valid URL"))
    }

    fn header_value<'a>(spec: &'a RequestSpec, name: &str) -> Option<&'a str> {
        spec.headers
            .iter()
            .find(|header| header.name.eq_ignore_ascii_case(name))
            .map(|header| header.value.as_str())
    }

    #[test]
    fn basic_encodes_user_and_password() {
        let mut request = spec("http://h/");
        Auth::Basic {
            username: "Aladdin".into(),
            password: "open sesame".into(),
        }
        .apply(&mut request);
        // The example from RFC 7617.
        assert_eq!(
            header_value(&request, "authorization"),
            Some("Basic QWxhZGRpbjpvcGVuIHNlc2FtZQ==")
        );
    }

    #[test]
    fn basic_handles_non_ascii_and_a_colon_in_the_password() {
        let mut request = spec("http://h/");
        Auth::Basic {
            username: "jörg".into(),
            password: "pa:ss".into(),
        }
        .apply(&mut request);
        let value = header_value(&request, "Authorization").expect("header");
        let decoded = STANDARD
            .decode(value.trim_start_matches("Basic "))
            .expect("base64");
        assert_eq!(String::from_utf8(decoded).expect("utf-8"), "jörg:pa:ss");
    }

    #[test]
    fn empty_basic_credentials_add_nothing() {
        let mut request = spec("http://h/");
        Auth::Basic {
            username: String::new(),
            password: String::new(),
        }
        .apply(&mut request);
        assert!(request.headers.is_empty());
    }

    #[test]
    fn bearer_trims_the_token_and_ignores_an_empty_one() {
        let mut request = spec("http://h/");
        Auth::Bearer {
            token: "  abc.def \n".into(),
        }
        .apply(&mut request);
        assert_eq!(
            header_value(&request, "Authorization"),
            Some("Bearer abc.def")
        );

        let mut empty = spec("http://h/");
        Auth::Bearer { token: "  ".into() }.apply(&mut empty);
        assert!(empty.headers.is_empty());
    }

    #[test]
    fn the_auth_tab_replaces_a_hand_typed_authorization_header() {
        let mut request = spec("http://h/");
        request.headers.push(Header {
            name: "authorization".into(),
            value: "Bearer old".into(),
        });
        Auth::Bearer {
            token: "new".into(),
        }
        .apply(&mut request);

        assert_eq!(request.headers.len(), 1);
        assert_eq!(header_value(&request, "Authorization"), Some("Bearer new"));
    }

    #[test]
    fn an_api_key_can_go_in_a_header() {
        let mut request = spec("http://h/");
        Auth::ApiKey {
            name: "X-Api-Key".into(),
            value: "k-123".into(),
            placement: ApiKeyPlacement::Header,
        }
        .apply(&mut request);
        assert_eq!(header_value(&request, "x-api-key"), Some("k-123"));
    }

    #[test]
    fn an_api_key_in_the_query_replaces_one_already_there_and_keeps_the_rest() {
        let mut request = spec("http://h/p?a=1&key=old&b=2");
        Auth::ApiKey {
            name: "key".into(),
            value: "n e w&".into(),
            placement: ApiKeyPlacement::Query,
        }
        .apply(&mut request);

        let pairs: Vec<(String, String)> = request
            .url
            .query_pairs()
            .map(|(key, value)| (key.into_owned(), value.into_owned()))
            .collect();
        assert_eq!(
            pairs,
            vec![
                ("a".to_owned(), "1".to_owned()),
                ("b".to_owned(), "2".to_owned()),
                ("key".to_owned(), "n e w&".to_owned()),
            ]
        );
        assert!(request.headers.is_empty());
    }

    #[test]
    fn an_incomplete_api_key_adds_nothing() {
        for (name, value) in [("", "v"), ("n", ""), ("  ", "v")] {
            let mut request = spec("http://h/");
            Auth::ApiKey {
                name: name.into(),
                value: value.into(),
                placement: ApiKeyPlacement::Header,
            }
            .apply(&mut request);
            assert!(request.headers.is_empty(), "{name:?}/{value:?}");
        }
    }

    #[test]
    fn none_leaves_the_request_alone() {
        let mut request = spec("http://h/?a=1");
        let before = request.clone();
        Auth::None.apply(&mut request);
        assert_eq!(request, before);
    }

    #[test]
    fn debug_output_never_contains_a_secret() {
        let secrets = [
            Auth::Basic {
                username: "u".into(),
                password: "hunter2".into(),
            },
            Auth::Bearer {
                token: "hunter2".into(),
            },
            Auth::ApiKey {
                name: "k".into(),
                value: "hunter2".into(),
                placement: ApiKeyPlacement::Header,
            },
        ];
        for auth in secrets {
            assert!(!format!("{auth:?}").contains("hunter2"), "{auth:?}");
        }
    }
}
