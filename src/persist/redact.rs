//! Removing secrets before anything is written to disk. When in doubt a value is
//! dropped: losing a saved value is harmless, saving a credential is not.

use crate::domain::variable_reference;
use serde_json::Value;
use url::form_urlencoded;

/// Substrings that mark a name as holding a secret, compared after lowercasing and
/// dropping `-`, `_`, and spaces (so `X-Api-Key` and `api_key` both match `apikey`).
const SECRET_MARKERS: [&str; 14] = [
    "authorization",
    "cookie",
    "token",
    "secret",
    "password",
    "passwd",
    "apikey",
    "accesskey",
    "session",
    "credential",
    "signature",
    "privatekey",
    "bearer",
    "jwt",
];

/// Names too short to use as substrings, matched whole.
const SECRET_EXACT: [&str; 7] = ["key", "auth", "pass", "pwd", "sig", "otp", "pin"];

pub fn is_secret_name(name: &str) -> bool {
    let normalized: String = name
        .chars()
        .filter(|character| !matches!(character, '-' | '_' | ' '))
        .flat_map(char::to_lowercase)
        .collect();
    SECRET_EXACT.contains(&normalized.as_str())
        || SECRET_MARKERS
            .iter()
            .any(|marker| normalized.contains(marker))
}

/// Strips `user:password@` and blanks the value of secret query parameters (and of
/// secret-looking fragment parameters, as OAuth redirects use). Works on text that
/// is not a valid URL yet, because requests are saved as typed.
pub fn redact_url(url: &str) -> String {
    let (without_fragment, fragment) = match url.split_once('#') {
        Some((before, after)) => (before, Some(after)),
        None => (url, None),
    };
    let (base, query) = match without_fragment.split_once('?') {
        Some((before, after)) => (before, Some(after)),
        None => (without_fragment, None),
    };

    let mut result = strip_userinfo(base);
    if let Some(query) = query {
        result.push('?');
        result.push_str(&redact_pairs(query));
    }
    if let Some(fragment) = fragment {
        result.push('#');
        // A fragment is usually an anchor; only parameter-like ones can hold tokens.
        if fragment.contains('=') {
            result.push_str(&redact_pairs(fragment));
        } else {
            result.push_str(fragment);
        }
    }
    result
}

fn strip_userinfo(base: &str) -> String {
    let Some((scheme, after)) = base.split_once("://") else {
        return base.to_owned();
    };
    let authority_end = after.find('/').unwrap_or(after.len());
    let (authority, path) = after.split_at(authority_end);
    let host = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    format!("{scheme}://{host}{path}")
}

/// `a=1&token=x` becomes `a=1&token=`. A segment without `=` is kept.
fn redact_pairs(pairs: &str) -> String {
    pairs
        .split('&')
        .map(|segment| match segment.split_once('=') {
            Some((key, value))
                if !value.is_empty()
                    && key_is_secret(key)
                    && variable_reference(value).is_none() =>
            {
                format!("{key}=")
            }
            _ => segment.to_owned(),
        })
        .collect::<Vec<_>>()
        .join("&")
}

fn key_is_secret(raw_key: &str) -> bool {
    let decoded = form_urlencoded::parse(raw_key.as_bytes())
        .next()
        .map(|(key, _)| key.into_owned())
        .unwrap_or_default();
    is_secret_name(&decoded)
}

/// Blanks the value of a header whose name marks it as secret.
pub fn redact_header_value(name: &str, value: &str) -> String {
    let reference = variable_reference(value).is_some()
        || value.split_once(' ').is_some_and(|(scheme, rest)| {
            ["Bearer", "Basic", "Token", "ApiKey"]
                .iter()
                .any(|known| scheme.eq_ignore_ascii_case(known))
                && variable_reference(rest).is_some()
        });
    if is_secret_name(name) && !reference {
        String::new()
    } else {
        value.to_owned()
    }
}

/// Blanks secret fields in a JSON body or a form-encoded body. Other text is kept
/// as typed. A JSON body is only rewritten when something was actually blanked, so
/// untouched bodies keep their formatting.
pub fn redact_body(body: &str) -> String {
    if body.trim_start().starts_with('<')
        && let Some(redacted) = super::body::redact_xml(body)
    {
        return redacted;
    }
    if let Ok(mut json) = serde_json::from_str::<Value>(body) {
        return if blank_secrets(&mut json) {
            serde_json::to_string_pretty(&json).unwrap_or_default()
        } else {
            body.to_owned()
        };
    }
    if looks_form_encoded(body) {
        return redact_pairs(body);
    }
    body.to_owned()
}

/// Returns whether anything was blanked.
fn blank_secrets(value: &mut Value) -> bool {
    let mut changed = false;
    match value {
        Value::Object(map) => {
            for (key, child) in map.iter_mut() {
                if is_secret_name(key) {
                    if !is_blank(child) {
                        *child = Value::String(String::new());
                        changed = true;
                    }
                } else {
                    changed |= blank_secrets(child);
                }
            }
        }
        Value::Array(items) => {
            for item in items {
                changed |= blank_secrets(item);
            }
        }
        _ => {}
    }
    changed
}

fn is_blank(value: &Value) -> bool {
    matches!(value, Value::String(text) if text.is_empty() || variable_reference(text).is_some())
}

fn looks_form_encoded(body: &str) -> bool {
    !body.is_empty()
        && body.contains('=')
        && !body.contains(char::is_whitespace)
        && !body.starts_with(['{', '['])
}

#[cfg(test)]
mod tests;
