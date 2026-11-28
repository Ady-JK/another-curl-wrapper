//! Redact every body draft, including inactive forms. Selected paths never persist.
use super::redact::{is_secret_name, redact_body, redact_header_value};
use crate::domain::{
    body::{BodyMode, BodySettings},
    variable_reference,
};

pub(super) fn redact_settings(body: &BodySettings) -> BodySettings {
    let mut body = body.clone();
    body.file = None;
    for field in &mut body.form {
        field.value = field_value(&field.key, &field.value);
    }
    for part in &mut body.multipart {
        part.file = None;
        part.field.value = field_value(&part.field.key, &part.field.value);
    }
    body
}
fn field_value(key: &str, value: &str) -> String {
    if key.contains("{{") && variable_reference(value).is_none() {
        return String::new();
    }
    redact_body(&redact_header_value(key, value))
}
pub(super) fn redact_typed_body(body: &str, mode: Option<BodyMode>) -> String {
    if variable_reference(body).is_some() {
        return body.into();
    }
    match mode {
        Some(BodyMode::Xml) => redact_xml(body).unwrap_or_default(),
        Some(BodyMode::Json) if serde_json::from_str::<serde_json::Value>(body).is_err() => {
            String::new()
        }
        _ => redact_body(body),
    }
}
/// Bounded, non-resolving XML parser. No DTDs, external entities, or file IO.
pub(super) fn redact_xml(body: &str) -> Option<String> {
    if body.len() > crate::format::MAX_PRETTY_BYTES {
        return None;
    }
    let doc = roxmltree::Document::parse_with_options(
        body,
        roxmltree::ParsingOptions {
            allow_dtd: false,
            nodes_limit: 100_000,
        },
    )
    .ok()?;
    let mut edits: Vec<(std::ops::Range<usize>, String)> = Vec::new();
    let mut covered = 0;
    for node in doc.descendants() {
        let range = node.range();
        if range.start < covered {
            continue;
        }
        if node.is_comment() || node.is_pi() {
            edits.push((range, String::new()));
            continue;
        }
        if !node.is_element() {
            continue;
        }
        for attr in node.attributes().filter(|a| is_secret_name(a.name())) {
            // Avoid range_value's documented limits on long attribute names and whitespace.
            let range = attr.range();
            let raw = &body[range.clone()];
            let eq = raw.find('=')?;
            let after = &raw[eq + 1..];
            let whitespace = after.len() - after.trim_start().len();
            let start = range.start + eq + 1 + whitespace + 1;
            let end = range.end.checked_sub(1)?;
            if start > end || !body.is_char_boundary(start) || !body.is_char_boundary(end) {
                return None;
            }
            let value = variable_reference(attr.value())
                .map(|n| format!("{{{{{n}}}}}"))
                .unwrap_or_default();
            edits.push((start..end, value));
        }
        if is_secret_name(node.tag_name().name()) {
            let raw = &body[range.clone()];
            let mut quote = None;
            let mut opening = None;
            for (index, ch) in raw.char_indices() {
                if let Some(q) = quote {
                    if ch == q {
                        quote = None;
                    }
                } else if ch == '\'' || ch == '"' {
                    quote = Some(ch);
                } else if ch == '>' {
                    opening = Some(index + 1);
                    break;
                }
            }
            let opening = opening?;
            if raw[..opening].ends_with("/>") {
                continue;
            }
            let end = raw.rfind("</")?;
            if end < opening {
                return None;
            }
            let value = node
                .text()
                .and_then(variable_reference)
                .map(|n| format!("{{{{{n}}}}}"))
                .unwrap_or_default();
            let inner = range.start + opening..range.start + end;
            covered = inner.end;
            edits.push((inner, value));
        }
    }
    if edits.is_empty() {
        return Some(body.into());
    }
    edits.sort_by_key(|(r, _)| r.start);
    let mut output = String::with_capacity(body.len());
    let mut end = 0;
    for (range, value) in edits {
        if range.start < end {
            continue;
        }
        output.push_str(&body[end..range.start]);
        output.push_str(&value);
        end = range.end;
    }
    output.push_str(&body[end..]);
    roxmltree::Document::parse(&output).ok()?;
    Some(output)
}
