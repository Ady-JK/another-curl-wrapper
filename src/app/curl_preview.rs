//! Keep the exact, memory-only cURL preview stable while its viewport scrolls.
use acw::{domain::RequestSpec, export::try_to_curl};
use gpui::SharedString;
use std::{cell::RefCell, sync::Arc};
#[derive(Default)]
pub(super) struct CurlPreview(RefCell<Option<Cached>>);
struct Cached {
    source: Result<RequestSpec, String>,
    rows: Arc<Vec<SharedString>>,
    widest: usize,
    valid: bool,
}
impl CurlPreview {
    pub fn rows(
        &self,
        source: Result<RequestSpec, String>,
    ) -> (Arc<Vec<SharedString>>, usize, bool) {
        let mut cache = self.0.borrow_mut();
        if !cache.as_ref().is_some_and(|c| c.source == source) {
            let rendered = source.as_ref().map_err(Clone::clone).and_then(try_to_curl);
            let valid = rendered.is_ok();
            let text = rendered.unwrap_or_else(|error| error);
            let rows = text
                .lines()
                .map(|line| SharedString::from(line.to_owned()))
                .collect::<Vec<_>>();
            let widest = rows
                .iter()
                .enumerate()
                .max_by_key(|(_, line)| line.len())
                .map_or(0, |(i, _)| i);
            *cache = Some(Cached {
                source,
                rows: Arc::new(rows),
                widest,
                valid,
            });
        }
        let c = cache.as_ref().unwrap();
        (c.rows.clone(), c.widest, c.valid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unchanged_preview_reuses_rows_and_request_changes_replace_them() {
        let cache = CurlPreview::default();
        let mut spec = RequestSpec::get("http://127.0.0.1/fixture".parse().unwrap());
        let (first, _, valid) = cache.rows(Ok(spec.clone()));
        assert!(valid);
        assert_eq!(
            first
                .iter()
                .map(|s| s.as_ref())
                .collect::<Vec<&str>>()
                .join("\n"),
            acw::export::to_curl(&spec)
        );
        assert!(Arc::ptr_eq(&first, &cache.rows(Ok(spec.clone())).0));
        spec.body = Some(b"changed".to_vec());
        let second = cache.rows(Ok(spec)).0;
        assert!(!Arc::ptr_eq(&first, &second));
        let (_, _, valid) = cache.rows(Err("Invalid URL".into()));
        assert!(!valid);
    }
}
