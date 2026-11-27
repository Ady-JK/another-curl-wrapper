//! Case-insensitive source search uses sparse row mapping and bounded SIMD-capable
//! standard-library character iterators; no lowercase copy of the payload.
use super::document_search::search_rows;
use super::{BodyMatches, DocumentIndex, MAX_BODY_MATCHES};
use std::sync::atomic::{AtomicBool, Ordering};
pub fn search_index(
    index: &DocumentIndex,
    source: &[u8],
    query: &str,
    cancel: &AtomicBool,
) -> Option<BodyMatches> {
    if query.is_empty()
        || query.bytes().any(|b| {
            b.is_ascii_whitespace() || matches!(b, b'"' | b'{' | b'}' | b'[' | b']' | b',' | b':')
        })
    {
        return search_rows(index.iter(source), query, cancel);
    }
    let text = std::str::from_utf8(source).ok()?;
    let mut frequencies = [0u32; 128];
    for b in source.iter().take(64 * 1024).copied().filter(u8::is_ascii) {
        frequencies[b.to_ascii_lowercase() as usize] += 1;
    }
    let (anchor, character) = query
        .char_indices()
        .filter(|(_, c)| c.is_ascii())
        .min_by_key(|(_, c)| frequencies[c.to_ascii_lowercase() as usize])
        .unwrap_or((0, query.chars().next()?));
    let low = character.to_ascii_lowercase();
    let high = character.to_ascii_uppercase();
    let mut out = BodyMatches::default();
    let mut scan = 0;
    let mut consumed = 0;
    while scan < text.len() {
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        let mut until = (scan + 64 * 1024).min(text.len());
        while !text.is_char_boundary(until) {
            until -= 1;
        }
        let mut lower = text[scan..until].match_indices(low).peekable();
        let mut upper = (low != high).then(|| text[scan..until].match_indices(high).peekable());
        let mut jump = None;
        loop {
            let l = lower.peek().map(|(i, _)| *i);
            let u = upper.as_mut().and_then(|iter| iter.peek().map(|(i, _)| *i));
            let position = match (l, u) {
                (Some(l), Some(u)) if u < l => {
                    upper.as_mut().unwrap().next();
                    u
                }
                (Some(l), _) => {
                    lower.next();
                    l
                }
                (_, Some(u)) => {
                    upper.as_mut().unwrap().next();
                    u
                }
                _ => break,
            };
            let Some(found) = (scan + position)
                .checked_sub(anchor)
                .filter(|i| *i >= consumed)
            else {
                continue;
            };
            if source
                .get(found..found + query.len())
                .is_some_and(|s| s.eq_ignore_ascii_case(query.as_bytes()))
            {
                let (line, _, end) = index.row_at_offset(source, found)?;
                let rows = index.rows(
                    source,
                    line..(line + query.len() / super::MAX_ROW_BYTES + 3).min(index.len()),
                );
                let matches = search_rows(rows.into_iter(), query, cancel)?;
                for mut hit in matches.matches.into_iter().filter(|m| m.line == 0) {
                    if out.matches.len() == MAX_BODY_MATCHES {
                        out.truncated = true;
                        return Some(out);
                    }
                    hit.line += line;
                    out.matches.push(hit);
                }
                consumed = end;
                jump = Some(end);
                break;
            }
        }
        scan = jump.unwrap_or(until);
    }
    Some(out)
}
