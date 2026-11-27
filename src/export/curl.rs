use crate::domain::{Method, RequestSpec};

/// Renders `spec` as a copy-pasteable `curl` command. This is text only: nothing
/// is executed, and header values are included exactly as they will be sent.
pub fn to_curl(spec: &RequestSpec) -> String {
    let mut parts = vec!["curl".to_owned()];
    if spec
        .headers
        .iter()
        .any(|h| h.name.eq_ignore_ascii_case("accept-encoding"))
    {
        parts.push("--compressed".into());
    }

    let body = spec
        .body
        .as_deref()
        .filter(|body| !body.is_empty())
        .map(String::from_utf8_lossy);

    if !spec.verify_tls {
        parts.push("-k".to_owned());
    }
    if spec.method == Method::Head {
        parts.push("--head".to_owned());
    } else if spec.method != Method::Get || body.is_some() {
        parts.push(format!("-X {}", spec.method));
    }
    parts.push(quote(spec.url.as_str()));

    for header in &spec.headers {
        parts.push(format!(
            "-H {}",
            quote(&format!("{}: {}", header.name, header.value))
        ));
    }
    if let Some(body) = body {
        parts.push(format!("--data-raw {}", quote(&body)));
    }

    parts.join(" \\\n  ")
}

/// Wraps `text` in single quotes, escaping embedded single quotes for POSIX shells.
fn quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

#[cfg(test)]
mod tests {
    use url::Url;

    use super::*;
    use crate::domain::Header;

    fn spec(method: Method, url: &str) -> RequestSpec {
        let mut spec = RequestSpec::get(Url::parse(url).expect("valid URL"));
        spec.method = method;
        spec
    }

    #[test]
    fn plain_get_is_just_the_url() {
        assert_eq!(
            to_curl(&spec(Method::Get, "http://127.0.0.1:8080/ok")),
            "curl \\\n  'http://127.0.0.1:8080/ok'"
        );
    }

    #[test]
    fn headers_become_h_flags() {
        let mut request = spec(Method::Get, "http://h/");
        request.headers.push(Header {
            name: "Accept".to_owned(),
            value: "application/json".to_owned(),
        });
        assert_eq!(
            to_curl(&request),
            "curl \\\n  'http://h/' \\\n  -H 'Accept: application/json'"
        );
    }

    #[test]
    fn post_with_body_names_the_method_and_data() {
        let mut request = spec(Method::Post, "http://h/orders");
        request.body = Some(br#"{"id":1}"#.to_vec());
        assert_eq!(
            to_curl(&request),
            "curl \\\n  -X POST \\\n  'http://h/orders' \\\n  --data-raw '{\"id\":1}'"
        );
    }

    #[test]
    fn non_get_without_body_still_names_the_method() {
        assert_eq!(
            to_curl(&spec(Method::Delete, "http://h/x")),
            "curl \\\n  -X DELETE \\\n  'http://h/x'"
        );
    }

    #[test]
    fn get_with_a_body_names_the_method() {
        let mut request = spec(Method::Get, "http://h/x");
        request.body = Some(b"q".to_vec());
        assert!(to_curl(&request).contains("-X GET"));
    }

    #[test]
    fn single_quotes_are_escaped_for_the_shell() {
        let mut request = spec(Method::Post, "http://h/");
        request.body = Some(b"it's".to_vec());
        assert!(to_curl(&request).ends_with(r"--data-raw 'it'\''s'"));
    }

    #[test]
    fn head_uses_the_head_flag_and_insecure_requests_use_k() {
        assert_eq!(
            to_curl(&spec(Method::Head, "http://h/x")),
            "curl \\\n  --head \\\n  'http://h/x'"
        );
        let mut request = spec(Method::Get, "https://h/");
        request.verify_tls = false;
        assert_eq!(to_curl(&request), "curl \\\n  -k \\\n  'https://h/'");
    }

    #[test]
    fn empty_body_is_not_sent_as_data() {
        let mut request = spec(Method::Post, "http://h/");
        request.body = Some(Vec::new());
        assert!(!to_curl(&request).contains("--data-raw"));
    }
}
