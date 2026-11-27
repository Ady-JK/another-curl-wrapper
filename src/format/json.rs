use serde_json::Value;
use std::io::{self, Write};

/// Input and formatted output are bounded independently; larger bodies are shown raw.
pub const MAX_PRETTY_BYTES: usize = 2 * 1024 * 1024;

pub(super) fn is_json(body: &[u8]) -> bool {
    use serde::Deserialize;
    let mut parser = serde_json::Deserializer::from_slice(body);
    serde::de::IgnoredAny::deserialize(&mut parser).is_ok() && parser.end().is_ok()
}

/// Pretty-prints `body` when it is valid JSON and small enough. Key order and
/// number text (such as `129.00`) are preserved.
pub fn pretty(body: &[u8]) -> Option<String> {
    if body.len() > MAX_PRETTY_BYTES {
        return None;
    }
    let value: Value = serde_json::from_slice(body).ok()?;
    let mut output = BoundedJson(Vec::new());
    serde_json::to_writer_pretty(&mut output, &value).ok()?;
    String::from_utf8(output.0).ok()
}

struct BoundedJson(Vec<u8>);

impl Write for BoundedJson {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.0.len().saturating_add(bytes.len()) > MAX_PRETTY_BYTES {
            return Err(io::Error::other(
                "formatted JSON exceeds the display budget",
            ));
        }
        self.0.extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenKind {
    Key,
    String,
    Number,
    Literal,
    Punct,
    Plain,
}

/// A run of one kind of text within a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Segment<'a> {
    pub kind: TokenKind,
    pub text: &'a str,
}

/// Splits one line of pretty-printed JSON into colorable segments. The segments
/// always concatenate back to the original line.
pub fn highlight_line(line: &str) -> Vec<Segment<'_>> {
    let mut segments = Vec::new();
    let mut index = 0;

    while index < line.len() {
        let start = index;
        let character = next_char(line, index);

        let kind = match character {
            '"' => {
                index = end_of_string(line, index);
                if line[index..].trim_start().starts_with(':') {
                    TokenKind::Key
                } else {
                    TokenKind::String
                }
            }
            '-' | '0'..='9' => {
                index = consume_while(line, index, |c| {
                    c.is_ascii_digit() || matches!(c, '-' | '+' | '.' | 'e' | 'E')
                });
                TokenKind::Number
            }
            c if c.is_ascii_alphabetic() => {
                index = consume_while(line, index, |c| c.is_ascii_alphabetic());
                TokenKind::Literal
            }
            '{' | '}' | '[' | ']' | ':' | ',' => {
                index += 1;
                TokenKind::Punct
            }
            c if c.is_whitespace() => {
                index = consume_while(line, index, char::is_whitespace);
                TokenKind::Plain
            }
            c => {
                index += c.len_utf8();
                TokenKind::Plain
            }
        };

        segments.push(Segment {
            kind,
            text: &line[start..index],
        });
    }

    segments
}

fn next_char(line: &str, index: usize) -> char {
    line[index..]
        .chars()
        .next()
        .expect("index is inside the line")
}

fn consume_while(line: &str, mut index: usize, accept: impl Fn(char) -> bool) -> usize {
    while index < line.len() {
        let character = next_char(line, index);
        if !accept(character) {
            break;
        }
        index += character.len_utf8();
    }
    index
}

/// Index just past the closing quote of the string starting at `start`.
fn end_of_string(line: &str, start: usize) -> usize {
    let mut index = start + 1;
    let mut escaped = false;
    while index < line.len() {
        let character = next_char(line, index);
        index += character.len_utf8();
        if escaped {
            escaped = false;
        } else if character == '\\' {
            escaped = true;
        } else if character == '"' {
            break;
        }
    }
    index
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(line: &str) -> Vec<(TokenKind, &str)> {
        highlight_line(line)
            .into_iter()
            .map(|segment| (segment.kind, segment.text))
            .collect()
    }

    #[test]
    fn pretty_prints_valid_json_with_two_space_indent() {
        let text = pretty(br#"{"a":[1,2]}"#).expect("valid JSON");
        assert_eq!(text, "{\n  \"a\": [\n    1,\n    2\n  ]\n}");
    }

    #[test]
    fn pretty_keeps_key_order_and_number_text() {
        let text = pretty(br#"{"z":1,"a":129.00}"#).expect("valid JSON");
        let z = text.find("\"z\"").expect("z present");
        let a = text.find("\"a\"").expect("a present");
        assert!(z < a, "key order changed: {text}");
        assert!(text.contains("129.00"), "number text changed: {text}");
    }

    #[test]
    fn pretty_rejects_invalid_json() {
        assert!(pretty(b"not json").is_none());
        assert!(pretty(b"").is_none());
    }

    #[test]
    fn pretty_skips_bodies_over_the_limit() {
        let mut body = vec![b' '; MAX_PRETTY_BYTES];
        body.extend_from_slice(b"{}");
        assert!(pretty(&body).is_none());
    }

    #[test]
    fn pretty_skips_small_json_whose_indentation_would_exceed_the_budget() {
        let body = format!(
            "{}{}{}",
            "[".repeat(96),
            vec!["0"; 20_000].join(","),
            "]".repeat(96)
        );
        assert!(body.len() < MAX_PRETTY_BYTES);
        assert!(serde_json::from_str::<Value>(&body).is_ok());
        assert!(pretty(body.as_bytes()).is_none());
    }

    #[test]
    fn highlights_a_key_and_a_string_value() {
        assert_eq!(
            kinds(r#"  "status": "confirmed","#),
            vec![
                (TokenKind::Plain, "  "),
                (TokenKind::Key, "\"status\""),
                (TokenKind::Punct, ":"),
                (TokenKind::Plain, " "),
                (TokenKind::String, "\"confirmed\""),
                (TokenKind::Punct, ","),
            ]
        );
    }

    #[test]
    fn highlights_numbers_and_literals() {
        assert_eq!(kinds(r#""n": -12.5e3"#)[3], (TokenKind::Number, "-12.5e3"));
        assert_eq!(kinds(r#""ok": true"#)[3], (TokenKind::Literal, "true"));
        assert_eq!(kinds(r#""x": null"#)[3], (TokenKind::Literal, "null"));
    }

    #[test]
    fn escaped_quotes_stay_inside_the_string() {
        let segments = kinds(r#""say": "he said \"hi\"""#);
        assert_eq!(segments[3], (TokenKind::String, r#""he said \"hi\"""#));
    }

    #[test]
    fn segments_always_rebuild_the_line() {
        for line in [
            "  \"a\": [1, 2, {\"b\": \"é日\"}],",
            "}",
            "",
            "   ",
            "\"unterminated",
            "weird ~ chars ☃",
        ] {
            let rebuilt: String = highlight_line(line)
                .into_iter()
                .map(|segment| segment.text)
                .collect();
            assert_eq!(rebuilt, line);
        }
    }
}
