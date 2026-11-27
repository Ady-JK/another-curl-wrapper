//! Finding text in a response body shown line by line.

/// One occurrence: a byte range inside line `line`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LineMatch {
    pub line: usize,
    pub start: usize,
    pub end: usize,
}

/// Every occurrence of `query` in `lines`, in order, ASCII-case-insensitively.
/// Occurrences do not overlap. An empty query finds nothing.
pub fn find(lines: &[String], query: &str) -> Vec<LineMatch> {
    if query.is_empty() {
        return Vec::new();
    }
    // ASCII lowercasing keeps every byte offset valid for the original text.
    let needle = query.to_ascii_lowercase();
    let mut matches = Vec::new();

    for (line, text) in lines.iter().enumerate() {
        let haystack = text.to_ascii_lowercase();
        let mut from = 0;
        while let Some(found) = haystack[from..].find(&needle) {
            let start = from + found;
            let end = start + needle.len();
            matches.push(LineMatch { line, start, end });
            from = end;
        }
    }
    matches
}

/// The match after (or before) `current`, wrapping around at the ends. With no
/// current match, forward picks the first and backward the last.
pub fn step(current: Option<usize>, count: usize, forward: bool) -> Option<usize> {
    if count == 0 {
        return None;
    }
    Some(match (current, forward) {
        (None, true) => 0,
        (None, false) => count - 1,
        (Some(index), true) => (index + 1) % count,
        (Some(index), false) => (index + count - 1) % count,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(text: &[&str]) -> Vec<String> {
        text.iter().map(|line| (*line).to_owned()).collect()
    }

    #[test]
    fn matches_are_found_in_order_with_their_positions() {
        let found = find(&lines(&["a foo b", "none", "foo foo"]), "foo");
        assert_eq!(
            found,
            vec![
                LineMatch {
                    line: 0,
                    start: 2,
                    end: 5
                },
                LineMatch {
                    line: 2,
                    start: 0,
                    end: 3
                },
                LineMatch {
                    line: 2,
                    start: 4,
                    end: 7
                },
            ]
        );
    }

    #[test]
    fn matching_ignores_ascii_case() {
        assert_eq!(find(&lines(&["Hello HELLO hello"]), "HeLLo").len(), 3);
    }

    #[test]
    fn matches_do_not_overlap() {
        assert_eq!(find(&lines(&["aaaa"]), "aa").len(), 2);
    }

    #[test]
    fn an_empty_query_or_empty_text_finds_nothing() {
        assert!(find(&lines(&["abc"]), "").is_empty());
        assert!(find(&[], "abc").is_empty());
        assert!(find(&lines(&[""]), "abc").is_empty());
    }

    #[test]
    fn offsets_stay_valid_around_multibyte_characters() {
        let found = find(&lines(&["é-é needle é"]), "needle");
        assert_eq!(found.len(), 1);
        let text = "é-é needle é";
        assert_eq!(&text[found[0].start..found[0].end], "needle");
    }

    #[test]
    fn stepping_wraps_in_both_directions() {
        assert_eq!(step(None, 3, true), Some(0));
        assert_eq!(step(None, 3, false), Some(2));
        assert_eq!(step(Some(2), 3, true), Some(0));
        assert_eq!(step(Some(0), 3, false), Some(2));
        assert_eq!(step(Some(1), 3, true), Some(2));
        assert_eq!(step(Some(0), 0, true), None);
    }
}
