use super::json;

/// Bodies are shown up to this size; the rest is summarized in one line.
pub const MAX_DISPLAY_BYTES: usize = 1024 * 1024;
pub const MAX_PAINTED_LINE_BYTES: usize = 16 * 1024;

/// Bound glyph shaping for a single visible line without changing saved/copied bytes.
pub fn line_for_display(line: &str) -> (&str, bool) {
    let mut end = line.len().min(MAX_PAINTED_LINE_BYTES);
    while !line.is_char_boundary(end) {
        end -= 1;
    }
    (&line[..end], end < line.len())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyKind {
    Empty,
    Json,
    Text,
    /// Not valid UTF-8, so it is described rather than shown.
    Binary,
    Hex,
}

/// A response body prepared for display, one entry per line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BodyPresentation {
    pub indexed: Option<std::sync::Arc<super::indexed_body::IndexedBody>>,
    pub kind: BodyKind,
    pub lines: Vec<String>,
    /// Bytes beyond `MAX_DISPLAY_BYTES` that are not in `lines`.
    pub hidden_bytes: usize,
    /// Prepared off-thread: a representative long row for horizontal layout.
    pub measure_line: usize,
}

impl BodyPresentation {
    /// The text a "copy body" action should place on the clipboard.
    pub fn copy_text(&self) -> Option<String> {
        if let Some(body) = &self.indexed {
            return std::str::from_utf8(body.bytes()).ok().map(str::to_owned);
        }
        match self.kind {
            BodyKind::Json | BodyKind::Text => Some(self.lines.join("\n")),
            BodyKind::Empty | BodyKind::Binary | BodyKind::Hex => None,
        }
    }
}

/// Original-body view: preserve text formatting, or render binary as hex.
pub fn present_raw(body: &[u8]) -> BodyPresentation {
    measure(present_raw_inner(body))
}
fn present_raw_inner(body: &[u8]) -> BodyPresentation {
    if body.is_empty() {
        return present(body);
    }
    let shown = &body[..body.len().min(MAX_DISPLAY_BYTES)];
    let text = match std::str::from_utf8(shown) {
        Ok(text) => Some(text),
        Err(error) if error.error_len().is_none() => {
            std::str::from_utf8(&shown[..error.valid_up_to()]).ok()
        }
        Err(_) => None,
    };
    if let Some(text) = text.filter(|text| {
        !text
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
    }) {
        return BodyPresentation {
            indexed: None,
            measure_line: 0,
            kind: if super::json::is_json(body) {
                BodyKind::Json
            } else {
                BodyKind::Text
            },
            lines: text.lines().map(str::to_owned).collect(),
            hidden_bytes: body.len() - text.len(),
        };
    }
    let lines = shown
        .chunks(16)
        .enumerate()
        .map(|(index, chunk)| {
            let hex = chunk
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<Vec<_>>()
                .join(" ");
            let ascii: String = chunk
                .iter()
                .map(|b| {
                    if b.is_ascii_graphic() || *b == b' ' {
                        *b as char
                    } else {
                        '.'
                    }
                })
                .collect();
            format!("{:08x}  {hex:47}  {ascii}", index * 16)
        })
        .collect();
    BodyPresentation {
        indexed: None,
        measure_line: 0,
        kind: BodyKind::Hex,
        lines,
        hidden_bytes: body.len() - shown.len(),
    }
}

pub fn present(body: &[u8]) -> BodyPresentation {
    measure(present_inner(body))
}
fn present_inner(body: &[u8]) -> BodyPresentation {
    if body.is_empty() {
        return BodyPresentation {
            indexed: None,
            measure_line: 0,
            kind: BodyKind::Empty,
            lines: Vec::new(),
            hidden_bytes: 0,
        };
    }

    if let Some(pretty) = json::pretty(body) {
        return BodyPresentation {
            indexed: None,
            measure_line: 0,
            kind: BodyKind::Json,
            lines: pretty.lines().map(str::to_owned).collect(),
            hidden_bytes: 0,
        };
    }

    let shown = &body[..body.len().min(MAX_DISPLAY_BYTES)];
    let text = match std::str::from_utf8(shown) {
        Ok(text) => text,
        // The cut landed inside a character: keep what is valid.
        Err(error) if error.error_len().is_none() => {
            std::str::from_utf8(&shown[..error.valid_up_to()]).unwrap_or_default()
        }
        Err(_) => {
            return BodyPresentation {
                indexed: None,
                measure_line: 0,
                kind: BodyKind::Binary,
                lines: vec![format!("Binary data, {} bytes", body.len())],
                hidden_bytes: 0,
            };
        }
    };

    BodyPresentation {
        indexed: None,
        measure_line: 0,
        kind: BodyKind::Text,
        lines: text.lines().map(str::to_owned).collect(),
        hidden_bytes: body.len() - text.len(),
    }
}

fn measure(mut body: BodyPresentation) -> BodyPresentation {
    body.measure_line = body
        .lines
        .iter()
        .enumerate()
        .max_by_key(|(_, line)| line_for_display(line).0.chars().count())
        .map_or(0, |(i, _)| i);
    body
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_body_has_no_lines() {
        let shown = present(b"");
        assert_eq!(shown.kind, BodyKind::Empty);
        assert!(shown.lines.is_empty());
        assert!(shown.copy_text().is_none());
    }

    #[test]
    fn json_is_pretty_printed_by_line() {
        let shown = present(br#"{"a":1}"#);
        assert_eq!(shown.kind, BodyKind::Json);
        assert_eq!(shown.lines, vec!["{", "  \"a\": 1", "}"]);
        assert_eq!(shown.copy_text().as_deref(), Some("{\n  \"a\": 1\n}"));
    }

    #[test]
    fn plain_text_is_split_into_lines() {
        let shown = present(b"hello\nworld");
        assert_eq!(shown.kind, BodyKind::Text);
        assert_eq!(shown.lines, vec!["hello", "world"]);
        assert_eq!(shown.hidden_bytes, 0);
    }

    #[test]
    fn invalid_utf8_is_described_not_shown() {
        let shown = present(&[0xff, 0xfe, 0x00, 0x01]);
        assert_eq!(shown.kind, BodyKind::Binary);
        assert_eq!(shown.lines, vec!["Binary data, 4 bytes"]);
        assert!(shown.copy_text().is_none());
    }

    #[test]
    fn raw_keeps_json_unformatted_and_binary_bytes_inspectable() {
        let raw = present_raw(br#"{"a":1}"#);
        assert_eq!(raw.kind, BodyKind::Json);
        assert_eq!(raw.lines, [r#"{"a":1}"#]);
        let binary = present_raw(&[0, 255, 42]);
        assert_eq!(binary.kind, BodyKind::Hex);
        assert!(binary.lines[0].contains("00 ff 2a"));
        assert!(binary.copy_text().is_none());
        assert_eq!(present_raw(b"\0").kind, BodyKind::Hex);
    }

    #[test]
    fn painted_lines_are_bounded_on_utf8_boundaries_without_changing_the_source() {
        let line = format!("{}☕tail", "x".repeat(MAX_PAINTED_LINE_BYTES - 1));
        let (shown, clipped) = line_for_display(&line);
        assert!(clipped);
        assert_eq!(shown.len(), MAX_PAINTED_LINE_BYTES - 1);
        assert!(line.ends_with("☕tail"));
        assert_eq!(line_for_display("ordinary"), ("ordinary", false));
    }

    #[test]
    fn long_text_is_cut_on_a_character_boundary_and_counts_the_rest() {
        // A two-byte character straddles the limit.
        let mut body = vec![b'a'; MAX_DISPLAY_BYTES - 1];
        body.extend_from_slice("é".as_bytes());
        body.extend_from_slice(b"tail");

        let shown = present(&body);

        assert_eq!(shown.kind, BodyKind::Text);
        assert_eq!(shown.hidden_bytes, body.len() - (MAX_DISPLAY_BYTES - 1));
    }
}

#[cfg(test)]
mod horizontal_tests {
    use super::*;
    #[test]
    fn prepared_bodies_measure_long_rows_without_changing_saved_text() {
        let shown = present_raw(b"short\nthis row is much longer\nend");
        assert_eq!(shown.measure_line, 1);
        assert_eq!(
            shown.copy_text().as_deref(),
            Some("short\nthis row is much longer\nend")
        );
        let shown = present(b"");
        assert_eq!(shown.measure_line, 0);
    }
}
