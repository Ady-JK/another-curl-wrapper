use super::*;

#[test]
fn secret_names_are_recognized_across_spellings() {
    for name in [
        "Authorization",
        "Proxy-Authorization",
        "Cookie",
        "Set-Cookie",
        "X-Api-Key",
        "api_key",
        "access_token",
        "refreshToken",
        "client_secret",
        "Password",
        "x-session-id",
        "key",
        "auth",
    ] {
        assert!(is_secret_name(name), "{name} should be secret");
    }
}

#[test]
fn ordinary_names_are_left_alone() {
    for name in [
        "Accept",
        "Content-Type",
        "User-Agent",
        "page",
        "author",
        "keyboard",
        "limit",
        "X-Request-ID",
        "monkey",
    ] {
        assert!(!is_secret_name(name), "{name} should not be secret");
    }
}

#[test]
fn url_credentials_are_removed() {
    assert_eq!(
        redact_url("https://alice:s3cret@example.com:8443/a/b"),
        "https://example.com:8443/a/b"
    );
    assert_eq!(redact_url("http://bob@h/x"), "http://h/x");
    assert_eq!(redact_url("http://h/path@with-at"), "http://h/path@with-at");
}

#[test]
fn secret_query_values_are_blanked_and_others_kept() {
    assert_eq!(
        redact_url("http://h/p?page=2&api_key=abc123&q=a%20b&token=xyz"),
        "http://h/p?page=2&api_key=&q=a%20b&token="
    );
    // An encoded key name is still recognized.
    assert_eq!(
        redact_url("http://h/?access%5Ftoken=abc"),
        "http://h/?access%5Ftoken="
    );
    // Already empty or valueless stays as typed.
    assert_eq!(redact_url("http://h/?token=&flag"), "http://h/?token=&flag");
}

#[test]
fn fragments_are_cleaned_only_when_they_look_like_parameters() {
    assert_eq!(
        redact_url("http://h/cb#access_token=abc&state=1"),
        "http://h/cb#access_token=&state=1"
    );
    assert_eq!(
        redact_url("http://h/page#section-2"),
        "http://h/page#section-2"
    );
}

#[test]
fn text_that_is_not_a_url_yet_is_still_cleaned() {
    assert_eq!(redact_url("htt"), "htt");
    assert_eq!(redact_url("http://u:p@"), "http://");
    assert_eq!(redact_url("?token=abc"), "?token=");
    assert_eq!(redact_url(""), "");
}

#[test]
fn header_values_follow_the_header_name() {
    assert_eq!(redact_header_value("Authorization", "Bearer abc"), "");
    assert_eq!(redact_header_value("Accept", "*/*"), "*/*");
}

#[test]
fn safe_variable_references_survive_but_mixed_literal_credentials_do_not() {
    assert_eq!(
        redact_header_value("Authorization", "Bearer {{access_token}}"),
        "Bearer {{access_token}}"
    );
    assert_eq!(
        redact_header_value("X-Api-Key", "{{api_key}}"),
        "{{api_key}}"
    );
    assert_eq!(
        redact_url("{{base_url}}/?token={{token}}"),
        "{{base_url}}/?token={{token}}"
    );
    assert_eq!(
        redact_body(r#"{"password":"{{password}}"}"#),
        r#"{"password":"{{password}}"}"#
    );
    for value in [
        "PRIVATE_VALUE{{token}}",
        "Bearer PRIVATE_VALUE{{token}}",
        "{{token}}PRIVATE_VALUE",
        "{{bad name}}",
    ] {
        assert_eq!(redact_header_value("Authorization", value), "");
        assert!(!redact_body(&format!("{{\"password\":\"{value}\"}}")).contains("PRIVATE_VALUE"));
    }
}

#[test]
fn json_bodies_lose_secret_fields_at_any_depth() {
    let body = r#"{"user":"ann","password":"hunter2","nested":{"api_key":"k","ok":1},"list":[{"token":"t"}]}"#;
    let cleaned: Value = serde_json::from_str(&redact_body(body)).expect("still JSON");
    assert_eq!(cleaned["user"], "ann");
    assert_eq!(cleaned["password"], "");
    assert_eq!(cleaned["nested"]["api_key"], "");
    assert_eq!(cleaned["nested"]["ok"], 1);
    assert_eq!(cleaned["list"][0]["token"], "");
    assert!(!redact_body(body).contains("hunter2"));
}

#[test]
fn a_secret_that_is_an_object_or_number_is_blanked_too() {
    let cleaned: Value =
        serde_json::from_str(&redact_body(r#"{"secret":{"a":1},"pin":1234}"#)).expect("JSON");
    assert_eq!(cleaned["secret"], "");
    assert_eq!(cleaned["pin"], "");
}

#[test]
fn a_json_body_without_secrets_keeps_its_exact_formatting() {
    let body = "{\n  \"product\": 42\n}";
    assert_eq!(redact_body(body), body);
}

#[test]
fn form_bodies_lose_secret_values() {
    assert_eq!(
        redact_body("user=ann&password=hunter2&remember=1"),
        "user=ann&password=&remember=1"
    );
}

#[test]
fn plain_text_is_kept_as_typed() {
    assert_eq!(redact_body("hello world = fine"), "hello world = fine");
    assert_eq!(redact_body(""), "");
}
