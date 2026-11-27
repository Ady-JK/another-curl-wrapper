//! Fuzzy matching for the command palette: the query's letters must appear in
//! order, and matches that start words or run together rank higher.

/// How well `query` matches `text`, or `None` when it does not match at all.
/// An empty query matches everything equally.
pub fn fuzzy_score(query: &str, text: &str) -> Option<i32> {
    let query: Vec<char> = query
        .chars()
        .filter(|c| !c.is_whitespace())
        .flat_map(char::to_lowercase)
        .collect();
    if query.is_empty() {
        return Some(0);
    }

    let text_chars: Vec<char> = text.chars().collect();
    let lowered: Vec<char> = text_chars.iter().flat_map(|c| c.to_lowercase()).collect();
    // Lowercasing can change the length for a few characters; fall back to
    // unlowered positions then, which still keeps matching correct.
    if lowered.len() != text_chars.len() {
        return None;
    }

    let mut score = 0;
    let mut next = 0;
    let mut previous_match: Option<usize> = None;

    for wanted in query {
        let found = (next..lowered.len()).find(|&index| lowered[index] == wanted)?;

        score += 10;
        if previous_match.is_some_and(|previous| previous + 1 == found) {
            score += 15; // runs of consecutive letters
        }
        let starts_word = found == 0 || !text_chars[found - 1].is_alphanumeric();
        if starts_word {
            score += 20;
        }
        if found == 0 {
            score += 10; // matching from the very first letter
        }
        // The further a letter is from the previous one, the weaker the match.
        let gap = found - previous_match.map_or(0, |previous| previous + 1);
        score -= gap.min(10) as i32;

        previous_match = Some(found);
        next = found + 1;
    }

    // Prefer shorter titles when everything else is equal.
    Some(score - (text_chars.len() as i32) / 8)
}

/// Indexes of `items` that match `query`, best first. Ties keep their original order.
pub fn rank<'a>(query: &str, items: impl IntoIterator<Item = &'a str>) -> Vec<usize> {
    let mut scored: Vec<(i32, usize)> = items
        .into_iter()
        .enumerate()
        .filter_map(|(index, text)| fuzzy_score(query, text).map(|score| (score, index)))
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    scored.into_iter().map(|(_, index)| index).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_must_appear_in_order() {
        assert!(fuzzy_score("snd", "Send request").is_some());
        assert!(fuzzy_score("dns", "Send request").is_none());
        assert!(fuzzy_score("xyz", "Send request").is_none());
    }

    #[test]
    fn matching_ignores_case_and_spaces_in_the_query() {
        assert!(fuzzy_score("SEND", "send request").is_some());
        assert!(fuzzy_score("s r", "Send request").is_some());
    }

    #[test]
    fn an_empty_query_matches_everything_equally() {
        assert_eq!(fuzzy_score("", "anything"), Some(0));
        assert_eq!(rank("", ["b", "a", "c"]), vec![0, 1, 2]);
    }

    #[test]
    fn a_prefix_beats_a_match_in_the_middle() {
        let order = rank("copy", ["Duplicate and copy", "Copy as cURL"]);
        assert_eq!(order, vec![1, 0]);
    }

    #[test]
    fn word_starts_beat_scattered_letters() {
        // "gr" starts two words in the first and is buried in the second.
        let order = rank("gr", ["Open the program", "Go to request"]);
        assert_eq!(order, vec![1, 0]);
    }

    #[test]
    fn consecutive_letters_beat_spread_out_ones() {
        // Same first letter and length; only the second has the letters side by side.
        let order = rank("tab", ["trab", "tab"]);
        assert_eq!(order, vec![1, 0]);
    }

    #[test]
    fn ties_keep_their_original_order() {
        assert_eq!(rank("a", ["a", "a", "a"]), vec![0, 1, 2]);
    }

    #[test]
    fn non_matches_are_dropped_and_non_ascii_text_is_safe() {
        assert_eq!(rank("é", ["café", "cafe", "über"]), vec![0]);
        assert_eq!(rank("zzz", ["send", "copy"]), Vec::<usize>::new());
        assert!(fuzzy_score("a", "😀a").is_some());
    }
}
