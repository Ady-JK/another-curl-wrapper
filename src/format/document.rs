//! Sparse, zero-copy response indexing. Only requested rows become strings/spans.
use super::TokenKind;
use serde::Deserialize;
use std::{
    ops::Range,
    sync::atomic::{AtomicBool, Ordering},
};
mod cursor;
use cursor::{Cursor, TokenBounds, Tokens};
pub const MAX_ROW_BYTES: usize = 1024;
const STRIDE: usize = 64;
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentRow {
    pub text: String,
    pub spans: Vec<(Range<usize>, TokenKind)>,
    pub continued: bool,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentIndex {
    checkpoints: Vec<Cursor>,
    long_tokens: Vec<TokenBounds>,
    count: usize,
    json: bool,
    pretty: bool,
    pub measure_row: usize,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IndexError {
    Binary,
    Canceled,
}
impl DocumentIndex {
    pub fn build(source: &[u8], pretty: bool, cancel: &AtomicBool) -> Result<Self, IndexError> {
        if cancel.load(Ordering::Relaxed) {
            return Err(IndexError::Canceled);
        }
        std::str::from_utf8(source).map_err(|_| IndexError::Binary)?;
        if source
            .iter()
            .any(|b| *b < 32 && !matches!(*b, b'\n' | b'\r' | b'\t'))
        {
            return Err(IndexError::Binary);
        }
        // IgnoredAny validates without building a JSON object tree or changing lexemes.
        let mut parser = serde_json::Deserializer::from_slice(source);
        let json = serde::de::IgnoredAny::deserialize(&mut parser).is_ok() && parser.end().is_ok();
        let pretty = pretty && json;
        let mut cursor = Cursor::default();
        let mut out = Self {
            checkpoints: Vec::new(),
            long_tokens: Vec::new(),
            count: 0,
            json,
            pretty,
            measure_row: 0,
        };
        let mut longest = 0;
        loop {
            if out.count % STRIDE == 0 {
                if cancel.load(Ordering::Relaxed) {
                    return Err(IndexError::Canceled);
                }
                out.checkpoints.push(cursor);
            }
            let Some(row) = cursor.next(
                source,
                pretty,
                json,
                false,
                &mut Tokens::Record(&mut out.long_tokens),
            ) else {
                break;
            };
            if row.bytes > longest {
                longest = row.bytes;
                out.measure_row = out.count;
            }
            out.count += 1;
        }
        Ok(out)
    }
    pub fn len(&self) -> usize {
        self.count
    }
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }
    pub fn is_json(&self) -> bool {
        self.json
    }
    pub fn index_bytes(&self) -> usize {
        self.checkpoints.capacity() * std::mem::size_of::<Cursor>()
            + self.long_tokens.capacity() * std::mem::size_of::<TokenBounds>()
    }
    pub fn rows(&self, source: &[u8], range: Range<usize>) -> Vec<DocumentRow> {
        let start = range.start.min(self.count);
        let end = range.end.min(self.count);
        if start >= end {
            return Vec::new();
        }
        let checkpoint = start / STRIDE;
        let mut cursor = self.checkpoints[checkpoint];
        for _ in checkpoint * STRIDE..start {
            cursor.next(
                source,
                self.pretty,
                self.json,
                false,
                &mut Tokens::Read(&self.long_tokens),
            );
        }
        (start..end)
            .filter_map(|_| {
                cursor
                    .next(
                        source,
                        self.pretty,
                        self.json,
                        true,
                        &mut Tokens::Read(&self.long_tokens),
                    )
                    .map(|r| r.row)
            })
            .collect()
    }
}

/// Sequential access reuses the lexer state instead of re-seeking at each row.
pub struct DocumentRows<'a> {
    source: &'a [u8],
    tokens: &'a [TokenBounds],
    cursor: Cursor,
    pretty: bool,
    json: bool,
    remaining: usize,
}
impl Iterator for DocumentRows<'_> {
    type Item = DocumentRow;
    fn next(&mut self) -> Option<Self::Item> {
        if self.remaining == 0 {
            return None;
        }
        self.remaining -= 1;
        self.cursor
            .next(
                self.source,
                self.pretty,
                self.json,
                true,
                &mut Tokens::Read(self.tokens),
            )
            .map(|r| r.row)
    }
}
impl DocumentIndex {
    pub fn iter<'a>(&'a self, source: &'a [u8]) -> DocumentRows<'a> {
        DocumentRows {
            source,
            tokens: &self.long_tokens,
            cursor: Cursor::default(),
            pretty: self.pretty,
            json: self.json,
            remaining: self.count,
        }
    }
}
impl DocumentIndex {
    /// Locate a source offset using the sparse table, replaying at most one stride.
    pub fn row_at_offset(
        &self,
        source: &[u8],
        offset: usize,
    ) -> Option<(usize, DocumentRow, usize)> {
        let checkpoint = self
            .checkpoints
            .partition_point(|c| c.position() <= offset)
            .saturating_sub(1);
        let mut cursor = *self.checkpoints.get(checkpoint)?;
        for line in checkpoint * STRIDE..self.count {
            let row = cursor.next(
                source,
                self.pretty,
                self.json,
                true,
                &mut Tokens::Read(&self.long_tokens),
            )?;
            if cursor.position() > offset {
                return Some((line, row.row, cursor.position()));
            }
        }
        None
    }
}
