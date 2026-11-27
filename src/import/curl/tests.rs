use super::from_curl;
use crate::domain::{Method, RequestSpec};
use crate::export::to_curl;

#[test]
fn imports_browser_request_with_repeated_headers_and_literal_body() {
    let imported = from_curl("curl 'http://127.0.0.1/echo' \\\n      -H 'X-Test: one' -H 'X-Test: two' --data-raw '{\"value\":\"$literal\"}'").unwrap();
    assert_eq!(imported.request.method, Method::Post);
    assert_eq!(
        imported
            .request
            .headers
            .iter()
            .filter(|h| h.name == "X-Test")
            .count(),
        2
    );
    assert_eq!(
        imported.request.body.as_deref(),
        Some(br#"{"value":"$literal"}"#.as_slice())
    );
    assert!(!imported.follow_redirects);
    assert!(imported.request.verify_tls);
}

#[test]
fn supports_attached_short_options_long_equals_auth_and_settings() {
    let imported = from_curl("curl --url=http://127.0.0.1/echo -XPATCH -H'X-Test: ok' -u'user:p:a:ss' -kL --max-time=2.5 -d'one=1' -d'two=2'").unwrap();
    assert_eq!(imported.request.method, Method::Patch);
    assert_eq!(
        imported.request.body.as_deref(),
        Some(b"one=1&two=2".as_slice())
    );
    assert_eq!(imported.request.timeout.as_millis(), 2500);
    assert!(!imported.request.verify_tls);
    assert!(imported.follow_redirects);
    assert!(
        imported
            .request
            .headers
            .iter()
            .any(|h| h.name == "Authorization" && h.value == "Basic dXNlcjpwOmE6c3M=")
    );
    assert!(!format!("{imported:?}").contains("user"));
}

#[test]
fn json_sets_defaults_but_explicit_headers_win_in_any_order() {
    for input in [
        "curl http://127.0.0.1/ --json '{}' -H 'Content-Type: custom/json'",
        "curl http://127.0.0.1/ -H 'Content-Type: custom/json' --json '{}'",
    ] {
        let spec = from_curl(input).unwrap().request;
        assert_eq!(spec.method, Method::Post);
        assert_eq!(
            spec.headers
                .iter()
                .filter(|h| h.name.eq_ignore_ascii_case("content-type"))
                .count(),
            1
        );
        assert!(
            spec.headers
                .iter()
                .any(|h| h.name == "Content-Type" && h.value == "custom/json")
        );
        assert!(
            spec.headers
                .iter()
                .any(|h| h.name == "Accept" && h.value == "application/json")
        );
    }
}

#[test]
fn get_appends_data_to_existing_query_and_head_has_no_body() {
    let imported =
        from_curl("curl -G 'http://127.0.0.1/?first=1' -d 'next=two' -d 'last=3'").unwrap();
    assert_eq!(imported.request.method, Method::Get);
    assert_eq!(
        imported.request.url.query(),
        Some("first=1&next=two&last=3")
    );
    assert!(imported.request.body.is_none());
    assert_eq!(
        from_curl("curl -sSI http://127.0.0.1/")
            .unwrap()
            .request
            .method,
        Method::Head
    );
}

#[test]
fn raw_at_sign_is_data_and_cookie_user_agent_and_referer_become_headers() {
    let spec = from_curl("curl http://127.0.0.1/ --data-raw '@literal' -b 'a=1; b=2' -A 'ACW' -e 'http://127.0.0.1/'").unwrap().request;
    assert_eq!(spec.body.as_deref(), Some(b"@literal".as_slice()));
    for name in ["Cookie", "User-Agent", "Referer"] {
        assert!(spec.headers.iter().any(|h| h.name == name));
    }
}

#[test]
fn refuses_unsupported_or_ambiguous_input_without_leaking_values() {
    for args in [
        "--config PRIVATE_VALUE",
        "--output PRIVATE_VALUE",
        "--proxy PRIVATE_VALUE",
        "--data @PRIVATE_VALUE",
        "--data-binary @PRIVATE_VALUE",
        "--json @PRIVATE_VALUE",
        "--cookie PRIVATE_VALUE",
        "--header @PRIVATE_VALUE",
        "--request PRIVATE_VALUE",
        "--form PRIVATE_VALUE",
        "--user PRIVATE_VALUE",
        "--max-time PRIVATE_VALUE",
        "--header 'PRIVATE_VALUE: bad\r\nInjected: value'",
        "--data x --head",
        "--json '{}' --data x",
        "--url http://127.0.0.1/",
        "-H 'X-Remove:'",
        "-X HEAD --data x",
    ] {
        let error =
            from_curl(&format!("curl http://127.0.0.1/ {args}")).expect_err("explicitly reject");
        assert!(!error.contains("PRIVATE_VALUE"));
    }
    for input in [
        "",
        "wget http://127.0.0.1/",
        "curl",
        "curl file:///PRIVATE_VALUE",
        "curl http://u:PRIVATE_VALUE@127.0.0.1/",
        "curl http://127.0.0.1/ --header",
        "curl http://127.0.0.1/{a,b}",
        "curl 'http://127.0.0.1/[1-3]'",
    ] {
        assert!(from_curl(input).is_err());
    }
}

#[test]
fn ipv6_is_not_confused_with_url_globbing() {
    assert!(from_curl("curl 'http://[::1]:8080/ok'").is_ok());
}

#[test]
fn export_import_round_trip_preserves_supported_requests() {
    for method in Method::ALL {
        let mut original = RequestSpec::get("https://127.0.0.1/echo?a=1&b=2".parse().unwrap());
        original.method = method;
        original.verify_tls = false;
        if method.allows_body() {
            original.body = Some(b"it's \"quoted\" $literal".to_vec());
            original.headers.push(crate::domain::Header {
                name: "Content-Type".into(),
                value: "text/plain".into(),
            });
        }
        assert_eq!(from_curl(&to_curl(&original)).unwrap().request, original);
    }
}

#[test]
fn rejects_oversized_input() {
    assert!(from_curl(&"x".repeat(1024 * 1024 + 1)).is_err());
}

#[test]
fn compressed_imports_negotiate_supported_codecs_and_round_trip() {
    let imported = from_curl("curl --compressed http://127.0.0.1/").unwrap();
    assert!(
        imported
            .request
            .headers
            .iter()
            .any(|h| h.name.eq_ignore_ascii_case("accept-encoding") && h.value == "gzip, br")
    );
    let exported = to_curl(&imported.request);
    assert!(exported.contains("--compressed"));
    assert_eq!(from_curl(&exported).unwrap().request, imported.request);
    let custom =
        from_curl("curl --compressed -H 'Accept-Encoding: gzip' http://127.0.0.1/").unwrap();
    assert_eq!(
        custom
            .request
            .headers
            .iter()
            .filter(|h| h.name.eq_ignore_ascii_case("accept-encoding"))
            .count(),
        1
    );
}
