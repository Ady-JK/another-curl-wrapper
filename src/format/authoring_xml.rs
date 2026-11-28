//! Small line-local XML lexer for authoring. It does not parse or resolve entities.
use super::{Segment, TokenKind};
pub fn highlight_xml_line(line: &str) -> Vec<Segment<'_>> {
    let mut out = Vec::new();
    let mut index = 0;
    let mut tag = false;
    while index < line.len() {
        let start = index;
        let b = line.as_bytes()[index];
        let kind = if b == b'<' {
            tag = true;
            index += 1;
            TokenKind::Punct
        } else if b == b'>' {
            tag = false;
            index += 1;
            TokenKind::Punct
        } else if tag && (b == b'"' || b == b'\'') {
            index += 1;
            while index < line.len() {
                let c = line.as_bytes()[index];
                index += 1;
                if c == b {
                    break;
                }
            }
            TokenKind::String
        } else if tag && (b.is_ascii_alphanumeric() || b == b'_' || b >= 128) {
            index += 1;
            while index < line.len()
                && !line.as_bytes()[index].is_ascii_whitespace()
                && !b"=/>\"'".contains(&line.as_bytes()[index])
            {
                index += 1;
            }
            TokenKind::Key
        } else {
            index += line[index..].chars().next().unwrap().len_utf8();
            TokenKind::Plain
        };
        out.push(Segment {
            kind,
            text: &line[start..index],
        });
    }
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unicode_attributes_and_incomplete_lines_preserve_every_byte() {
        for line in [
            "<é name=\"☕>字\">text</é>",
            "<node x='incomplete",
            "text ☕ &amp; more",
        ] {
            let spans = highlight_xml_line(line);
            assert_eq!(spans.iter().map(|s| s.text).collect::<String>(), line);
        }
        assert!(
            highlight_xml_line("<x value=\"hi\"/>")
                .iter()
                .any(|s| s.kind == TokenKind::String && s.text == "\"hi\"")
        );
    }
}
