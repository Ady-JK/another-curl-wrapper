//! Build the same resolved request for transport and cURL display/copy.
use std::time::Duration;

use super::{Auth, Environment, Header, Method, RequestSpec, Resolver, parse_request_url};

pub struct RequestTemplate<'a> {
    pub method: Method,
    pub url: &'a str,
    pub headers: Vec<Header>,
    pub body: Option<&'a str>,
    pub auth: Auth,
    pub verify_tls: bool,
    pub timeout: Duration,
    pub response_body_limit: usize,
}

impl RequestTemplate<'_> {
    pub fn resolve(self, environment: Option<&Environment>) -> Result<RequestSpec, String> {
        let resolver = Resolver::new(environment)?;
        let url = resolver.render(self.url)?;
        let mut spec = RequestSpec::get(
            parse_request_url(&url)
                .map_err(|_| "The request URL must resolve to a valid HTTP or HTTPS URL.")?,
        );
        spec.method = self.method;
        spec.verify_tls = self.verify_tls;
        spec.timeout = self.timeout;
        spec.response_body_limit = self.response_body_limit;
        for header in self.headers {
            spec.headers.push(Header {
                name: resolver.render(&header.name)?,
                value: resolver.render(&header.value)?,
            });
        }
        spec.body = self
            .body
            .map(|body| resolver.render(body).map(String::into_bytes))
            .transpose()?;
        let auth = match self.auth {
            Auth::None => Auth::None,
            Auth::Basic { username, password } => Auth::Basic {
                username: resolver.render(&username)?,
                password: resolver.render(&password)?,
            },
            Auth::Bearer { token } => Auth::Bearer {
                token: resolver.render(&token)?,
            },
            Auth::ApiKey {
                name,
                value,
                placement,
            } => Auth::ApiKey {
                name: resolver.render(&name)?,
                value: resolver.render(&value)?,
                placement,
            },
        };
        auth.apply(&mut spec);
        if spec.headers.iter().any(|h| {
            h.name.is_empty()
                || !h
                    .name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b))
                || h.value.bytes().any(|b| b == 127 || (b < 32 && b != b'\t'))
        }) {
            return Err("A resolved header contains an invalid name or control characters.".into());
        }
        Ok(spec)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{DEFAULT_TIMEOUT, Variable};

    fn template<'a>(url: &'a str) -> RequestTemplate<'a> {
        RequestTemplate {
            method: Method::Post,
            url,
            headers: vec![Header {
                name: "X-Test".into(),
                value: "{{name}}".into(),
            }],
            body: Some("{\"name\":\"{{name}}\"}"),
            auth: Auth::Bearer {
                token: "{{token}}".into(),
            },
            verify_tls: true,
            timeout: DEFAULT_TIMEOUT,
            response_body_limit: crate::domain::DEFAULT_RESPONSE_BODY_LIMIT,
        }
    }

    fn environment() -> Environment {
        Environment {
            name: "Local".into(),
            variables: vec![
                Variable {
                    name: "base_url".into(),
                    value: "http://127.0.0.1:8080".into(),
                    secret: false,
                },
                Variable {
                    name: "name".into(),
                    value: "example".into(),
                    secret: false,
                },
                Variable {
                    name: "token".into(),
                    value: "fixture-secret".into(),
                    secret: true,
                },
            ],
        }
    }

    #[test]
    fn builds_url_headers_body_and_auth_from_one_environment() {
        let environment = environment();
        let spec = template("{{base_url}}/echo")
            .resolve(Some(&environment))
            .unwrap();
        assert_eq!(spec.url.as_str(), "http://127.0.0.1:8080/echo");
        assert_eq!(
            spec.body.as_deref(),
            Some(b"{\"name\":\"example\"}".as_slice())
        );
        assert!(
            spec.headers
                .iter()
                .any(|h| h.name == "Authorization" && h.value == "Bearer fixture-secret")
        );
        assert!(
            spec.headers
                .iter()
                .any(|h| h.name == "X-Test" && h.value == "example")
        );
    }

    #[test]
    fn refuses_header_injection_and_invalid_resolved_urls_without_echoing_values() {
        let mut environment = environment();
        environment.variables[1].value = "PRIVATE_VALUE\r\nInjected: yes".into();
        let error = template("{{base_url}}/echo")
            .resolve(Some(&environment))
            .unwrap_err();
        assert!(!error.contains("PRIVATE_VALUE"));
        environment.variables[0].value = "PRIVATE_VALUE".into();
        let error = template("{{base_url}}/echo")
            .resolve(Some(&environment))
            .unwrap_err();
        assert!(!error.contains("PRIVATE_VALUE"));
    }
}
