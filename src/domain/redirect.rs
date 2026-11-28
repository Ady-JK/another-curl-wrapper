//! What to do with a 3xx response. Pure rules, shared by the manual "Follow"
//! button and automatic following.

use std::fmt;

use ::url::Url;

use super::{Header, Method, RequestRun, RequestSpec, ResponseSnapshot, RunOutcome};

/// Automatic following stops after this many hops.
pub const MAX_REDIRECTS: usize = 10;

/// Sent with the original request only; never forwarded to a different origin.
const CREDENTIAL_HEADERS: [&str; 3] = ["authorization", "cookie", "proxy-authorization"];
/// Describe the body, so they go away when the body does.
const BODY_HEADERS: [&str; 4] = [
    "content-type",
    "content-length",
    "content-encoding",
    "transfer-encoding",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NextHop {
    pub request: RequestSpec,
    pub status: u16,
    /// The target has a different scheme, host, or port, so credentials were dropped.
    pub cross_origin: bool,
    /// The redirect goes from https to http.
    pub downgrades_to_http: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RedirectError {
    MissingLocation,
    UploadOriginChange,
    InvalidLocation(String),
    UnsupportedScheme(String),
}

impl fmt::Display for RedirectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UploadOriginChange => f.write_str("a selected file is not forwarded to another origin; review the destination and send explicitly"),
            Self::MissingLocation => f.write_str("the redirect has no Location header"),
            Self::InvalidLocation(text) => write!(f, "the Location is not a valid URL: {text}"),
            Self::UnsupportedScheme(scheme) => {
                write!(f, "the redirect points to an unsupported scheme: {scheme}")
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Redirect {
    NotRedirect,
    Follow(NextHop),
    /// A redirect that cannot be followed, and why.
    Blocked(RedirectError),
}

pub fn is_redirect_status(status: u16) -> bool {
    matches!(status, 301 | 302 | 303 | 307 | 308)
}

/// Decides what a finished run asks for next.
pub fn classify(run: &RequestRun) -> Redirect {
    let RunOutcome::Completed(response) = &run.outcome else {
        return Redirect::NotRedirect;
    };
    if !is_redirect_status(response.status) {
        return Redirect::NotRedirect;
    }
    match next_hop(&run.request, response) {
        Ok(hop) => Redirect::Follow(hop),
        Err(error) => Redirect::Blocked(error),
    }
}

/// An inspection contains no request/response body or credential headers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RedirectTarget {
    pub url: Url,
    pub method: Method,
    pub cross_origin: bool,
    pub downgrades_to_http: bool,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RedirectInspection {
    NotRedirect,
    Ready(RedirectTarget),
    Blocked(RedirectError),
}
pub fn inspect_redirect(run: &RequestRun) -> RedirectInspection {
    let RunOutcome::Completed(response) = &run.outcome else {
        return RedirectInspection::NotRedirect;
    };
    if !is_redirect_status(response.status) {
        return RedirectInspection::NotRedirect;
    }
    match redirect_target(&run.request, response) {
        Ok(target) => RedirectInspection::Ready(target),
        Err(error) => RedirectInspection::Blocked(error),
    }
}
fn redirect_target(
    current: &RequestSpec,
    response: &ResponseSnapshot,
) -> Result<RedirectTarget, RedirectError> {
    let location = response
        .headers
        .iter()
        .find(|header| header.name.eq_ignore_ascii_case("location"))
        .map(|header| header.value.trim())
        .filter(|value| !value.is_empty())
        .ok_or(RedirectError::MissingLocation)?;

    let target = current
        .url
        .join(location)
        .map_err(|error| RedirectError::InvalidLocation(format!("{location} ({error})")))?;
    if !matches!(target.scheme(), "http" | "https") {
        return Err(RedirectError::UnsupportedScheme(target.scheme().to_owned()));
    }

    let cross_origin = current.url.origin() != target.origin();
    let downgrades_to_http = current.url.scheme() == "https" && target.scheme() == "http";

    let method = method_after(response.status, current.method);
    if cross_origin
        && method == current.method
        && current.upload.as_ref().is_some_and(|u| u.has_files())
    {
        return Err(RedirectError::UploadOriginChange);
    }
    Ok(RedirectTarget {
        url: target,
        method,
        cross_origin,
        downgrades_to_http,
    })
}

fn next_hop(current: &RequestSpec, response: &ResponseSnapshot) -> Result<NextHop, RedirectError> {
    let RedirectTarget {
        url: target,
        method,
        cross_origin,
        downgrades_to_http,
    } = redirect_target(current, response)?;
    let headers = current
        .headers
        .iter()
        // The Host header belongs to the old target.
        .filter(|header| !header.name.eq_ignore_ascii_case("host"))
        .filter(|header| !(cross_origin && is_one_of(header, &CREDENTIAL_HEADERS)))
        .filter(|header| !(method != current.method && is_one_of(header, &BODY_HEADERS)))
        .cloned()
        .collect();

    Ok(NextHop {
        request: RequestSpec {
            method,
            url: target,
            headers,
            // A request that became a GET has no body to send.
            body: if method == current.method {
                current.body.clone()
            } else {
                None
            },
            upload: if method == current.method {
                current.upload.clone()
            } else {
                None
            },
            timeout: current.timeout,
            verify_tls: current.verify_tls,
            response_body_limit: current.response_body_limit,
        },
        status: response.status,
        cross_origin,
        downgrades_to_http,
    })
}

/// 303, and 301/302 after a POST, turn the request into a GET; 307 and 308 keep it.
fn method_after(status: u16, method: Method) -> Method {
    match (status, method) {
        (303, _) => Method::Get,
        (301 | 302, Method::Post) => Method::Get,
        (_, method) => method,
    }
}

fn is_one_of(header: &Header, names: &[&str]) -> bool {
    names
        .iter()
        .any(|name| header.name.eq_ignore_ascii_case(name))
}

/// The absolute URL a Location header resolves to, for display.
pub fn resolve_location(base: &Url, location: &str) -> Option<Url> {
    base.join(location.trim()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{ConnectionInfo, Timings};

    fn header(name: &str, value: &str) -> Header {
        Header {
            name: name.to_owned(),
            value: value.to_owned(),
        }
    }

    fn run(
        method: Method,
        url: &str,
        headers: Vec<Header>,
        body: Option<&str>,
        status: u16,
        location: Option<&str>,
    ) -> RequestRun {
        let mut request = RequestSpec::get(Url::parse(url).expect("valid URL"));
        request.method = method;
        request.headers = headers;
        request.body = body.map(|text| text.as_bytes().to_vec());

        RequestRun {
            request,
            timings: Timings::default(),
            connection: ConnectionInfo::default(),
            outcome: RunOutcome::Completed(ResponseSnapshot {
                decoded: None,
                decoding_error: None,
                status,
                http_version: "HTTP/1.1".to_owned(),
                headers: location
                    .map(|value| header("Location", value))
                    .into_iter()
                    .collect(),
                body: Vec::new(),
            }),
        }
    }

    fn follow(run: &RequestRun) -> NextHop {
        match classify(run) {
            Redirect::Follow(hop) => hop,
            other => panic!("expected to follow, got {other:?}"),
        }
    }

    #[test]
    fn only_the_five_redirect_statuses_are_followed() {
        for status in [301, 302, 303, 307, 308] {
            assert!(is_redirect_status(status), "{status}");
        }
        for status in [200, 300, 304, 305, 404, 500] {
            assert!(!is_redirect_status(status), "{status}");
        }
    }

    #[test]
    fn a_non_redirect_or_failed_run_is_left_alone() {
        assert_eq!(
            classify(&run(Method::Get, "http://h/", vec![], None, 200, None)),
            Redirect::NotRedirect
        );
        let mut failed = run(Method::Get, "http://h/", vec![], None, 302, Some("/x"));
        failed.outcome = RunOutcome::Failed(crate::domain::RunError::Timeout);
        assert_eq!(classify(&failed), Redirect::NotRedirect);
    }

    #[test]
    fn relative_locations_resolve_against_the_current_url() {
        let hop = follow(&run(
            Method::Get,
            "http://h/a/b?q=1",
            vec![],
            None,
            302,
            Some("../c"),
        ));
        assert_eq!(hop.request.url.as_str(), "http://h/c");
        let hop = follow(&run(
            Method::Get,
            "http://h/a",
            vec![],
            None,
            302,
            Some("/root"),
        ));
        assert_eq!(hop.request.url.as_str(), "http://h/root");
        let hop = follow(&run(
            Method::Get,
            "http://h/a",
            vec![],
            None,
            301,
            Some("https://other/x"),
        ));
        assert_eq!(hop.request.url.as_str(), "https://other/x");
    }

    #[test]
    fn a_post_becomes_a_get_after_302_and_303_and_loses_its_body() {
        let headers = vec![
            header("Content-Type", "application/json"),
            header("X-Keep", "1"),
        ];
        for status in [302, 303] {
            let hop = follow(&run(
                Method::Post,
                "http://h/",
                headers.clone(),
                Some("{}"),
                status,
                Some("/next"),
            ));
            assert_eq!(hop.request.method, Method::Get, "{status}");
            assert!(hop.request.body.is_none(), "{status}");
            assert_eq!(hop.request.headers, vec![header("X-Keep", "1")], "{status}");
        }
    }

    #[test]
    fn a_303_turns_any_method_into_a_get() {
        let hop = follow(&run(
            Method::Delete,
            "http://h/",
            vec![],
            None,
            303,
            Some("/done"),
        ));
        assert_eq!(hop.request.method, Method::Get);
    }

    #[test]
    fn a_307_and_308_keep_method_headers_and_body() {
        for status in [307, 308] {
            let hop = follow(&run(
                Method::Post,
                "http://h/",
                vec![header("Content-Type", "text/plain")],
                Some("data"),
                status,
                Some("/next"),
            ));
            assert_eq!(hop.request.method, Method::Post);
            assert_eq!(hop.request.body.as_deref(), Some(b"data".as_slice()));
            assert_eq!(
                hop.request.headers,
                vec![header("Content-Type", "text/plain")]
            );
        }
    }

    #[test]
    fn a_301_keeps_put_and_delete() {
        let hop = follow(&run(
            Method::Put,
            "http://h/",
            vec![],
            Some("x"),
            301,
            Some("/n"),
        ));
        assert_eq!(hop.request.method, Method::Put);
        assert_eq!(hop.request.body.as_deref(), Some(b"x".as_slice()));
    }

    #[test]
    fn credentials_stay_on_the_same_origin() {
        let headers = vec![header("Authorization", "Bearer t"), header("Cookie", "a=b")];
        let hop = follow(&run(
            Method::Get,
            "http://h/",
            headers.clone(),
            None,
            302,
            Some("/same"),
        ));
        assert!(!hop.cross_origin);
        assert_eq!(hop.request.headers, headers);
    }

    #[test]
    fn credentials_never_cross_to_another_origin() {
        let headers = vec![
            header("authorization", "Bearer t"),
            header("COOKIE", "a=b"),
            header("Proxy-Authorization", "Basic x"),
            header("Accept", "*/*"),
        ];
        // A different host, a different port, and a different scheme all count.
        for target in ["http://evil/x", "http://h:81/x", "https://h/x"] {
            let hop = follow(&run(
                Method::Get,
                "http://h/",
                headers.clone(),
                None,
                302,
                Some(target),
            ));
            assert!(hop.cross_origin, "{target}");
            assert_eq!(
                hop.request.headers,
                vec![header("Accept", "*/*")],
                "{target}"
            );
        }
    }

    #[test]
    fn a_host_header_is_not_carried_to_the_new_target() {
        let hop = follow(&run(
            Method::Get,
            "http://h/",
            vec![header("Host", "old.example")],
            None,
            302,
            Some("/n"),
        ));
        assert!(hop.request.headers.is_empty());
    }

    #[test]
    fn a_downgrade_from_https_to_http_is_flagged() {
        let hop = follow(&run(
            Method::Get,
            "https://h/",
            vec![],
            None,
            302,
            Some("http://h/x"),
        ));
        assert!(hop.downgrades_to_http);
        let hop = follow(&run(
            Method::Get,
            "http://h/",
            vec![],
            None,
            302,
            Some("https://h/x"),
        ));
        assert!(!hop.downgrades_to_http);
    }

    #[test]
    fn the_verification_setting_and_timeout_carry_over() {
        let mut first = run(Method::Get, "https://h/", vec![], None, 302, Some("/n"));
        first.request.verify_tls = false;
        first.request.timeout = std::time::Duration::from_secs(7);
        let hop = follow(&first);
        assert!(!hop.request.verify_tls);
        assert_eq!(hop.request.timeout, std::time::Duration::from_secs(7));
    }

    #[test]
    fn unfollowable_redirects_say_why() {
        assert_eq!(
            classify(&run(Method::Get, "http://h/", vec![], None, 302, None)),
            Redirect::Blocked(RedirectError::MissingLocation)
        );
        assert_eq!(
            classify(&run(
                Method::Get,
                "http://h/",
                vec![],
                None,
                302,
                Some("   ")
            )),
            Redirect::Blocked(RedirectError::MissingLocation)
        );
        assert!(matches!(
            classify(&run(Method::Get, "http://h/", vec![], None, 302, Some("ftp://h/x"))),
            Redirect::Blocked(RedirectError::UnsupportedScheme(scheme)) if scheme == "ftp"
        ));
        assert!(matches!(
            classify(&run(
                Method::Get,
                "http://h/",
                vec![],
                None,
                302,
                Some("http://[")
            )),
            Redirect::Blocked(RedirectError::InvalidLocation(_))
        ));
    }
}
