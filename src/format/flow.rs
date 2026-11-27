//! Compact row previews keep long URLs out of the scrolling layout path.
pub fn flow_url_preview(url: &str) -> String {
    let mut chars = url.char_indices();
    if let Some((end, _)) = chars.nth(159) {
        if chars.next().is_some() {
            return format!("{}…", &url[..end]);
        }
    }
    url.to_owned()
}
#[cfg(test)]
mod tests {
    #[test]
    fn url_previews_are_bounded_and_full_values_are_unchanged() {
        let full = format!("https://127.0.0.1/{}", "界a".repeat(2000));
        let preview = super::flow_url_preview(&full);
        assert!(preview.chars().count() <= 160);
        assert!(preview.ends_with('…'));
        assert!(full.starts_with(preview.trim_end_matches('…')));
        assert_eq!(
            super::flow_url_preview("https://127.0.0.1/ok"),
            "https://127.0.0.1/ok"
        );
    }
}
