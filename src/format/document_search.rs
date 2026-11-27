//! Background search over bounded visual rows, including split string values.
use super::{DocumentRow, LineMatch};
use std::{
    collections::VecDeque,
    sync::atomic::{AtomicBool, Ordering},
};
pub const MAX_BODY_MATCHES: usize = 10_000;
#[derive(Debug, Default)]
pub struct BodyMatches {
    pub matches: Vec<LineMatch>,
    pub truncated: bool,
}
pub fn search_rows(
    rows: impl Iterator<Item = DocumentRow>,
    query: &str,
    cancel: &AtomicBool,
) -> Option<BodyMatches> {
    let mut out = BodyMatches::default();
    if query.is_empty() {
        return Some(out);
    }
    let needle = query.to_ascii_lowercase();
    let mut tail = String::new();
    let mut positions = VecDeque::new();
    let mut processed = 0usize;
    for (line, row) in rows.enumerate() {
        if line % 64 == 0 && cancel.load(Ordering::Relaxed) {
            return None;
        }
        if !row.continued {
            tail.clear();
            positions.clear();
            processed = 0;
        }
        positions.push_back((line, processed, row.text.len()));
        let start = processed - tail.len();
        let prefix = tail.len();
        let mut haystack = tail;
        haystack.push_str(&row.text);
        haystack.make_ascii_lowercase();
        for (found, _) in haystack.match_indices(&needle) {
            if found + needle.len() <= prefix {
                continue;
            }
            if out.matches.len() == MAX_BODY_MATCHES {
                out.truncated = true;
                return Some(out);
            }
            let at = start + found;
            let &(line, begin, len) = positions
                .iter()
                .rev()
                .find(|(_, begin, _)| *begin <= at)
                .unwrap();
            out.matches.push(LineMatch {
                line,
                start: at - begin,
                end: (at - begin + needle.len()).min(len),
            });
        }
        processed += row.text.len();
        let mut keep = haystack
            .len()
            .saturating_sub(needle.len().saturating_sub(1));
        while !haystack.is_char_boundary(keep) {
            keep += 1;
        }
        tail = haystack[keep..].to_owned();
        let earliest = processed - tail.len();
        while positions
            .front()
            .is_some_and(|(_, begin, len)| begin + len <= earliest)
        {
            positions.pop_front();
        }
    }
    Some(out)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn row(text: &str, continued: bool) -> DocumentRow {
        DocumentRow {
            text: text.into(),
            spans: vec![],
            continued,
        }
    }
    #[test]
    fn search_crosses_only_visual_continuations_and_preserves_unicode_offsets() {
        let rows = vec![
            row("é aBC", false),
            row("def ☕", true),
            row("ABC", false),
            row("def", false),
        ];
        let found = search_rows(rows.into_iter(), "ABCDEF", &AtomicBool::new(false)).unwrap();
        assert_eq!(
            found.matches,
            vec![LineMatch {
                line: 0,
                start: 3,
                end: 6
            }]
        );
    }
    #[test]
    fn search_is_bounded_cancelable_and_handles_tiny_chunks() {
        let found = search_rows(
            (0..MAX_BODY_MATCHES + 1).map(|_| row("a", false)),
            "A",
            &AtomicBool::new(false),
        )
        .unwrap();
        assert_eq!(found.matches.len(), MAX_BODY_MATCHES);
        assert!(found.truncated);
        assert!(
            search_rows(
                vec![row("a", false)].into_iter(),
                "a",
                &AtomicBool::new(true)
            )
            .is_none()
        );
        let found = search_rows(
            vec![row("ab", false), row("cd", true), row("ef", true)].into_iter(),
            "bcde",
            &AtomicBool::new(false),
        )
        .unwrap();
        assert_eq!(found.matches[0].line, 0);
    }
}
pub use super::source_search::search_index;
