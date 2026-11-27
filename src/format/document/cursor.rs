//! Resumable lexical formatter; checkpoints include partially displayed tokens.
use super::{DocumentRow, MAX_ROW_BYTES, TokenKind};
pub(super) type TokenBounds = (usize, usize, TokenKind);
pub(super) enum Tokens<'a> {
    Record(&'a mut Vec<TokenBounds>),
    Read(&'a [TokenBounds]),
}
impl Tokens<'_> {
    fn get(&self, start: usize) -> Option<(usize, TokenKind)> {
        if let Self::Read(tokens) = self {
            tokens
                .binary_search_by_key(&start, |t| t.0)
                .ok()
                .map(|i| (tokens[i].1, tokens[i].2))
        } else {
            None
        }
    }
    fn record(&mut self, start: usize, end: usize, kind: TokenKind) {
        if end - start > MAX_ROW_BYTES {
            if let Self::Record(tokens) = self {
                tokens.push((start, end, kind));
            }
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Cursor {
    pos: usize,
    token_end: usize,
    kind: TokenKind,
    depth: u16,
    continued: bool,
}
impl Default for Cursor {
    fn default() -> Self {
        Self {
            pos: 0,
            token_end: 0,
            kind: TokenKind::Plain,
            depth: 0,
            continued: false,
        }
    }
}
pub(super) struct BuiltRow {
    pub row: DocumentRow,
    pub bytes: usize,
}
struct Builder {
    row: DocumentRow,
    bytes: usize,
    materialize: bool,
}
impl Builder {
    fn new(materialize: bool, continued: bool) -> Self {
        Self {
            row: DocumentRow {
                text: String::new(),
                spans: Vec::new(),
                continued,
            },
            bytes: 0,
            materialize,
        }
    }
    fn append(&mut self, text: &str, kind: TokenKind) {
        let start = self.bytes;
        self.bytes += text.len();
        if self.materialize {
            self.row.text.push_str(text);
            if kind != TokenKind::Plain && !text.is_empty() {
                if let Some((range, k)) = self.row.spans.last_mut() {
                    if *k == kind && range.end == start {
                        range.end = self.bytes;
                        return;
                    }
                }
                self.row.spans.push((start..self.bytes, kind));
            }
        }
    }
    fn finish(self) -> BuiltRow {
        BuiltRow {
            row: self.row,
            bytes: self.bytes,
        }
    }
}
impl Cursor {
    pub fn next(
        &mut self,
        source: &[u8],
        pretty: bool,
        json: bool,
        materialize: bool,
        tokens: &mut Tokens<'_>,
    ) -> Option<BuiltRow> {
        if pretty {
            self.pretty_row(source, materialize, tokens)
        } else {
            self.raw_row(source, json, materialize, tokens)
        }
    }
    fn pretty_row(
        &mut self,
        s: &[u8],
        materialize: bool,
        tokens: &mut Tokens<'_>,
    ) -> Option<BuiltRow> {
        if self.token_end == 0 {
            self.pos = skip_space(s, self.pos);
        }
        if self.pos >= s.len() {
            return None;
        }
        let mut out = Builder::new(materialize, self.continued);
        if !self.continued {
            let depth = self
                .depth
                .saturating_sub(u16::from(matches!(s[self.pos], b'}' | b']')));
            // JSON validation bounds depth; indentation never scales with document size.
            let indent = usize::from(depth) * 2;
            if materialize {
                out.append(&" ".repeat(indent), TokenKind::Plain);
            } else {
                out.bytes = indent;
            }
        }
        self.continued = false;
        let indent = out.bytes;
        loop {
            if self.token_end > 0 {
                self.copy_token(s, &mut out);
                if self.token_end > 0 {
                    self.continued = true;
                    break;
                }
                if out.bytes >= MAX_ROW_BYTES {
                    self.continued = true;
                    break;
                }
                continue;
            }
            self.pos = skip_space(s, self.pos);
            if self.pos >= s.len() {
                break;
            }
            match s[self.pos] {
                b'{' | b'[' => {
                    let open = s[self.pos];
                    out.append(if open == b'{' { "{" } else { "[" }, TokenKind::Punct);
                    self.pos += 1;
                    self.pos = skip_space(s, self.pos);
                    let close = if open == b'{' { b'}' } else { b']' };
                    if s.get(self.pos) == Some(&close) {
                        out.append(if close == b'}' { "}" } else { "]" }, TokenKind::Punct);
                        self.pos += 1;
                    } else {
                        self.depth += 1;
                        break;
                    }
                }
                b'}' | b']' => {
                    if out.bytes > indent {
                        break;
                    }
                    out.append(
                        if s[self.pos] == b'}' { "}" } else { "]" },
                        TokenKind::Punct,
                    );
                    self.depth = self.depth.saturating_sub(1);
                    self.pos += 1;
                }
                b',' => {
                    out.append(",", TokenKind::Punct);
                    self.pos += 1;
                    break;
                }
                b':' => {
                    out.append(":", TokenKind::Punct);
                    out.append(" ", TokenKind::Plain);
                    self.pos += 1;
                }
                _ => {
                    self.begin_token(s, tokens);
                }
            }
            if out.bytes >= MAX_ROW_BYTES {
                self.continued = true;
                break;
            }
        }
        Some(out.finish())
    }
    fn raw_row(
        &mut self,
        s: &[u8],
        json: bool,
        materialize: bool,
        tokens: &mut Tokens<'_>,
    ) -> Option<BuiltRow> {
        if self.pos >= s.len() {
            return None;
        }
        let mut out = Builder::new(materialize, self.continued);
        self.continued = false;
        while self.pos < s.len() && out.bytes < MAX_ROW_BYTES {
            if json && self.token_end > 0 {
                let before = self.pos;
                self.copy_token(s, &mut out);
                if self.pos == before {
                    break;
                }
                continue;
            }
            if s[self.pos] == b'\n' {
                self.pos += 1;
                return Some(out.finish());
            }
            if s[self.pos] == b'\r' && s.get(self.pos + 1) == Some(&b'\n') {
                self.pos += 2;
                return Some(out.finish());
            }
            if json {
                match s[self.pos] {
                    b'"' | b'-' | b'0'..=b'9' | b't' | b'f' | b'n' => {
                        self.begin_token(s, tokens);
                        continue;
                    }
                    b'{' | b'}' | b'[' | b']' | b':' | b',' => {
                        out.append(
                            std::str::from_utf8(&s[self.pos..self.pos + 1]).unwrap(),
                            TokenKind::Punct,
                        );
                        self.pos += 1;
                        continue;
                    }
                    _ => {}
                }
            }
            let start = self.pos;
            self.pos += 1;
            // Copy bounded plain runs in one slice rather than allocating per character.
            while self.pos < s.len()
                && self.pos - start < MAX_ROW_BYTES - out.bytes
                && !matches!(
                    s[self.pos],
                    b'\n' | b'\r' | b'"' | b'{' | b'}' | b'[' | b']' | b':' | b',' | b'-' | b'0'
                        ..=b'9' | b't' | b'f' | b'n'
                )
            {
                self.pos += 1;
            }
            while self.pos > start && self.pos < s.len() && (s[self.pos] & 0xc0) == 0x80 {
                self.pos -= 1;
            }
            if self.pos == start {
                break;
            }
            out.append(
                std::str::from_utf8(&s[start..self.pos]).unwrap(),
                TokenKind::Plain,
            );
        }
        if self.pos < s.len() && s[self.pos] == b'\n' {
            self.pos += 1;
        } else {
            self.continued = self.pos < s.len();
        }
        Some(out.finish())
    }
    fn begin_token(&mut self, s: &[u8], tokens: &mut Tokens<'_>) {
        let start = self.pos;
        if let Some((end, kind)) = tokens.get(start) {
            self.token_end = end;
            self.kind = kind;
            return;
        }
        if s[start] == b'"' {
            let mut end = start + 1;
            while end < s.len() {
                match s[end] {
                    b'\\' => end += 2,
                    b'"' => {
                        end += 1;
                        break;
                    }
                    _ => end += 1,
                }
            }
            self.token_end = end.min(s.len());
            self.kind = if s.get(skip_space(s, self.token_end)) == Some(&b':') {
                TokenKind::Key
            } else {
                TokenKind::String
            };
        } else {
            self.token_end = start;
            while self.token_end < s.len()
                && !matches!(
                    s[self.token_end],
                    b' ' | b'\t' | b'\r' | b'\n' | b',' | b'}' | b']'
                )
            {
                self.token_end += 1;
            }
            self.kind = if matches!(s[start], b'-' | b'0'..=b'9') {
                TokenKind::Number
            } else {
                TokenKind::Literal
            };
        }
        tokens.record(start, self.token_end, self.kind);
    }
    fn copy_token(&mut self, s: &[u8], out: &mut Builder) {
        let mut end = self.token_end.min(self.pos + MAX_ROW_BYTES - out.bytes);
        while end > self.pos && end < s.len() && (s[end] & 0xc0) == 0x80 {
            end -= 1;
        }
        // A new row always has room for a complete UTF-8 scalar.
        if end == self.pos {
            return;
        }
        out.append(std::str::from_utf8(&s[self.pos..end]).unwrap(), self.kind);
        self.pos = end;
        if self.pos == self.token_end {
            self.token_end = 0;
        }
    }
}
fn skip_space(s: &[u8], mut pos: usize) -> usize {
    while pos < s.len() && s[pos].is_ascii_whitespace() {
        pos += 1;
    }
    pos
}
impl Cursor {
    pub(super) fn position(&self) -> usize {
        self.pos
    }
}
