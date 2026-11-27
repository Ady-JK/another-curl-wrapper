//! Owns a shared immutable run; indexing never copies the received/decoded payload.
use super::{
    BodyKind, BodyPresentation, DocumentIndex, DocumentRow, IndexError, MAX_DISPLAY_BYTES,
    TokenKind, highlight_line, line_for_display, present, present_raw,
};
use crate::domain::{HistoryEntry, RunOutcome};
use std::{
    ops::Range,
    sync::{Arc, atomic::AtomicBool},
};
pub struct IndexedBody {
    entry: Arc<HistoryEntry>,
    raw: bool,
    pub index: DocumentIndex,
}
impl std::fmt::Debug for IndexedBody {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("IndexedBody")
            .field("rows", &self.index.len())
            .field("index_bytes", &self.index.index_bytes())
            .finish()
    }
}
impl PartialEq for IndexedBody {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.entry, &other.entry) && self.raw == other.raw && self.index == other.index
    }
}
impl Eq for IndexedBody {}
impl IndexedBody {
    pub fn bytes(&self) -> &[u8] {
        let RunOutcome::Completed(response) = &self.entry.run.outcome else {
            unreachable!()
        };
        if self.raw {
            &response.body
        } else {
            response.display_body()
        }
    }
}
pub fn present_shared(
    entry: Arc<HistoryEntry>,
    raw: bool,
    cancel: &AtomicBool,
) -> Result<BodyPresentation, IndexError> {
    let RunOutcome::Completed(response) = &entry.run.outcome else {
        return Ok(present(b""));
    };
    let bytes = if raw {
        &response.body
    } else {
        response.display_body()
    };
    let index = match DocumentIndex::build(bytes, !raw, cancel) {
        Ok(index) => index,
        Err(IndexError::Binary) => {
            return Ok(if raw {
                present_raw(bytes)
            } else {
                present(bytes)
            });
        }
        Err(error) => return Err(error),
    };
    if bytes.len() <= MAX_DISPLAY_BYTES && index.len() <= 16_384 {
        let rows = index.rows(bytes, 0..index.len());
        let total = rows.iter().map(|r| r.text.len() + 1).sum::<usize>();
        if !rows.iter().any(|r| r.continued) && total <= super::MAX_PRETTY_BYTES {
            return Ok(BodyPresentation {
                kind: if bytes.is_empty() {
                    BodyKind::Empty
                } else if index.is_json() {
                    BodyKind::Json
                } else {
                    BodyKind::Text
                },
                measure_line: index.measure_row,
                indexed: None,
                lines: rows.into_iter().map(|r| r.text).collect(),
                hidden_bytes: 0,
            });
        }
    }
    Ok(BodyPresentation {
        kind: if index.is_json() {
            BodyKind::Json
        } else {
            BodyKind::Text
        },
        measure_line: index.measure_row,
        indexed: Some(Arc::new(IndexedBody { entry, raw, index })),
        lines: Vec::new(),
        hidden_bytes: 0,
    })
}
impl BodyPresentation {
    pub fn row_count(&self) -> usize {
        self.indexed
            .as_ref()
            .map_or(self.lines.len(), |b| b.index.len())
    }
    pub fn rows(&self, range: Range<usize>) -> Vec<DocumentRow> {
        if let Some(body) = &self.indexed {
            return body.index.rows(body.bytes(), range);
        }
        range
            .filter_map(|i| self.lines.get(i))
            .map(|line| {
                let (text, _) = line_for_display(line);
                let mut offset = 0;
                let spans = if self.kind == BodyKind::Json {
                    highlight_line(text)
                        .into_iter()
                        .filter_map(|seg| {
                            let start = offset;
                            offset += seg.text.len();
                            (seg.kind != TokenKind::Plain).then_some((start..offset, seg.kind))
                        })
                        .collect()
                } else {
                    Vec::new()
                };
                DocumentRow {
                    text: text.into(),
                    spans,
                    continued: false,
                }
            })
            .collect()
    }
    /// Full copy is explicit. Call on a worker; long visual continuations add no bytes.
    pub fn full_copy_text(&self) -> Option<String> {
        if let Some(body) = &self.indexed {
            // Large responses retain exact source text rather than expanding another document.
            return std::str::from_utf8(body.bytes()).ok().map(str::to_owned);
        }
        self.copy_text()
    }
}

impl BodyPresentation {
    pub fn search(
        &self,
        query: &str,
        cancel: &std::sync::atomic::AtomicBool,
    ) -> Option<super::BodyMatches> {
        if let Some(body) = &self.indexed {
            super::document_search::search_index(&body.index, body.bytes(), query, cancel)
        } else {
            super::document_search::search_rows(
                self.lines.iter().map(|line| DocumentRow {
                    text: line.clone(),
                    spans: Vec::new(),
                    continued: false,
                }),
                query,
                cancel,
            )
        }
    }
}
