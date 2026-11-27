//! Keeps the URL text and the params table in step.
//!
//! The URL text is the source of truth. Query text is handled raw (no percent
//! decoding), so what the user typed is what they see.

use super::KeyValueRow;

/// Splits `url_text` into (everything before `?`, query text, fragment starting at `#`).
fn split_url(url_text: &str) -> (&str, Option<&str>, &str) {
    let (before_fragment, fragment) = match url_text.find('#') {
        Some(index) => (&url_text[..index], &url_text[index..]),
        None => (url_text, ""),
    };
    match before_fragment.split_once('?') {
        Some((base, query)) => (base, Some(query), fragment),
        None => (before_fragment, None, fragment),
    }
}

/// The query parameters currently in the URL text, in order.
pub fn query_rows(url_text: &str) -> Vec<KeyValueRow> {
    let (_, query, _) = split_url(url_text);
    query
        .unwrap_or_default()
        .split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| match pair.split_once('=') {
            Some((key, value)) => KeyValueRow::new(key, value),
            None => KeyValueRow::new(pair, ""),
        })
        .collect()
}

/// Rewrites the query of `url_text` from the enabled, named rows.
pub fn apply_query_rows(url_text: &str, rows: &[KeyValueRow]) -> String {
    let (base, _, fragment) = split_url(url_text);
    let pairs: Vec<String> = rows
        .iter()
        .filter(|row| row.enabled && !row.key.is_empty())
        .map(|row| format!("{}={}", row.key, row.value))
        .collect();

    if pairs.is_empty() {
        format!("{base}{fragment}")
    } else {
        format!("{base}?{}{fragment}", pairs.join("&"))
    }
}

/// Refreshes `rows` after the URL text changed: enabled rows come from the URL,
/// and rows the user switched off are kept at the end.
pub fn merge_url_query(rows: &mut Vec<KeyValueRow>, url_text: &str) {
    let mut merged = query_rows(url_text);
    merged.extend(rows.iter().filter(|row| !row.enabled).cloned());
    *rows = merged;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_rows_from_the_query() {
        let rows = query_rows("http://h/p?a=1&b=&c");
        assert_eq!(
            rows,
            vec![
                KeyValueRow::new("a", "1"),
                KeyValueRow::new("b", ""),
                KeyValueRow::new("c", ""),
            ]
        );
    }

    #[test]
    fn no_query_means_no_rows() {
        assert!(query_rows("http://h/p").is_empty());
        assert!(query_rows("http://h/p?").is_empty());
    }

    #[test]
    fn values_may_contain_equals_signs() {
        let rows = query_rows("http://h/?token=a=b");
        assert_eq!(rows, vec![KeyValueRow::new("token", "a=b")]);
    }

    #[test]
    fn applying_rows_rewrites_only_the_query() {
        let rows = vec![KeyValueRow::new("x", "1"), KeyValueRow::new("y", "2")];
        assert_eq!(
            apply_query_rows("http://h/p?old=1#top", &rows),
            "http://h/p?x=1&y=2#top"
        );
    }

    #[test]
    fn applying_no_enabled_rows_drops_the_question_mark() {
        let mut row = KeyValueRow::new("x", "1");
        row.enabled = false;
        assert_eq!(apply_query_rows("http://h/p?x=1", &[row]), "http://h/p");
    }

    #[test]
    fn merging_keeps_disabled_rows_after_the_url_rows() {
        let mut off = KeyValueRow::new("debug", "1");
        off.enabled = false;
        let mut rows = vec![KeyValueRow::new("stale", "9"), off.clone()];

        merge_url_query(&mut rows, "http://h/p?fresh=2");

        assert_eq!(rows, vec![KeyValueRow::new("fresh", "2"), off]);
    }
}
