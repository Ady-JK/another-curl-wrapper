//! Bounded, pure request-editor checks and variable completion. No IO or evaluation.
use crate::domain::body::BodyMode;
use std::ops::Range;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckKind {
    Plain,
    Valid,
    Invalid,
    Template,
    TooLarge,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BodyCheck {
    pub kind: CheckKind,
    pub line: usize,
    pub column: usize,
    pub message: &'static str,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Completion {
    pub replace: Range<usize>,
    pub prefix: String,
}
pub fn check_body(mode: BodyMode, source: &str) -> BodyCheck {
    let check = |kind, message, line, column| BodyCheck {
        kind,
        message,
        line,
        column,
    };
    if source.len() > super::MAX_PRETTY_BYTES {
        return check(CheckKind::TooLarge, "Live checks paused above 2 MiB", 0, 0);
    }
    if source.trim().is_empty() {
        return check(CheckKind::Plain, "Empty body", 0, 0);
    }
    if !matches!(mode, BodyMode::Json | BodyMode::Xml) {
        return check(CheckKind::Plain, "UTF-8 text", 0, 0);
    }
    if source.contains("{{") {
        return check(
            CheckKind::Template,
            "Template: values resolve when sending",
            0,
            0,
        );
    }
    if mode == BodyMode::Json {
        use serde::Deserialize;
        let mut parser = serde_json::Deserializer::from_str(source);
        match serde::de::IgnoredAny::deserialize(&mut parser).and_then(|_| parser.end()) {
            Ok(()) => check(CheckKind::Valid, "Valid JSON", 0, 0),
            Err(error) if error.to_string().starts_with("recursion limit") => check(
                CheckKind::TooLarge,
                "Live check nesting limit reached",
                0,
                0,
            ),
            Err(error) => check(
                CheckKind::Invalid,
                if error.is_eof() {
                    "Incomplete JSON"
                } else {
                    "Invalid JSON"
                },
                error.line(),
                error.column(),
            ),
        }
    } else {
        match roxmltree::Document::parse_with_options(
            source,
            roxmltree::ParsingOptions {
                allow_dtd: false,
                nodes_limit: 100_000,
            },
        ) {
            Ok(_) => check(CheckKind::Valid, "Valid XML", 0, 0),
            Err(roxmltree::Error::NodesLimitReached) => {
                check(CheckKind::TooLarge, "Live check node limit reached", 0, 0)
            }
            Err(roxmltree::Error::DtdDetected) => {
                check(CheckKind::TooLarge, "DTD validation is disabled", 0, 0)
            }
            Err(error) => {
                let pos = error.pos();
                check(
                    CheckKind::Invalid,
                    "Invalid XML",
                    pos.row as usize,
                    pos.col as usize,
                )
            }
        }
    }
}
pub fn completion_context(source: &str, cursor: usize) -> Option<Completion> {
    let before = source.get(..cursor)?;
    let mut lower = before.len().saturating_sub(256);
    while !before.is_char_boundary(lower) {
        lower += 1;
    }
    let start = lower + before[lower..].rfind("{{")?;
    if before[..start]
        .bytes()
        .rev()
        .take(256)
        .take_while(|b| *b == b'\\')
        .count()
        % 2
        == 1
    {
        return None;
    }
    let prefix = before.get(start + 2..)?.trim_start();
    if prefix.len() > 128
        || !prefix
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
    {
        return None;
    }
    let mut upper = source.len().min(cursor.saturating_add(132));
    while !source.is_char_boundary(upper) {
        upper -= 1;
    }
    let after = source.get(cursor..upper)?;
    let mut end = cursor;
    if let Some(close) = after.find("}}")
        && close <= 128
        && after[..close]
            .trim_end()
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
    {
        end += close + 2;
    }
    Some(Completion {
        replace: start..end,
        prefix: prefix.into(),
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn diagnostics_are_bounded_and_report_positions_without_echoing_values() {
        assert_eq!(
            check_body(BodyMode::Json, "{\"n\":129.00}").kind,
            CheckKind::Valid
        );
        let bad = check_body(BodyMode::Json, "{\n\"private\": ]}");
        assert_eq!(bad.kind, CheckKind::Invalid);
        assert_eq!(bad.line, 2);
        assert!(!bad.message.contains("private"));
        assert_eq!(
            check_body(
                BodyMode::Json,
                &" ".repeat(super::super::MAX_PRETTY_BYTES + 1)
            )
            .kind,
            CheckKind::TooLarge
        );
        assert_eq!(
            check_body(BodyMode::Json, "{\"n\":{{number}}}").kind,
            CheckKind::Template
        );
        assert_eq!(
            check_body(BodyMode::Xml, "<root><n>129.00</n></root>").kind,
            CheckKind::Valid
        );
        assert_ne!(
            check_body(
                BodyMode::Xml,
                "<!DOCTYPE x [<!ENTITY v 'value'>]><x>&v;</x>"
            )
            .kind,
            CheckKind::Valid
        );
    }
    #[test]
    fn completion_is_local_and_handles_utf8_at_window_edges() {
        let source = format!("{}☕{{{{pro", "字".repeat(100_000));
        let completion = completion_context(&source, source.len()).unwrap();
        assert_eq!(&source[completion.replace], "{{pro");
        let source = format!("{{{{pro{}", "字".repeat(100_000));
        assert_eq!(completion_context(&source, 5).unwrap().replace, 0..5);
        assert!(completion_context(&source, source.len()).is_none());
    }
    #[test]
    fn completion_replaces_an_existing_reference_without_duplicate_braces() {
        let source = "{\"name\":\"{{project_name}}\"}";
        let cursor = source.find("project").unwrap() + 3;
        let completion = completion_context(source, cursor).unwrap();
        assert_eq!(completion.prefix, "pro");
        let mut text = source.to_owned();
        text.replace_range(completion.replace, "{{project_id}}");
        assert_eq!(text, "{\"name\":\"{{project_id}}\"}");
        assert!(completion_context(r"\{{pro", 6).is_none());
        assert!(completion_context("{{already}}", 11).is_none());
        assert!(completion_context("{{with space", 12).is_none());
        assert!(completion_context("abc", 1).is_none());
    }
}
