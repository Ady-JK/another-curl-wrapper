//! A small viewport cache avoids re-lexing rows during fractional scrolling.
use acw::format::{BodyPresentation, DocumentRow};
use std::ops::Range;
#[derive(Default)]
pub(super) struct BodyRows(Vec<(Range<usize>, Vec<DocumentRow>)>);
impl BodyRows {
    pub fn rows(&mut self, body: &BodyPresentation, range: Range<usize>) -> Vec<DocumentRow> {
        self.get(range, body.row_count(), |range| body.rows(range))
    }
    fn get(
        &mut self,
        range: Range<usize>,
        total: usize,
        load: impl FnOnce(Range<usize>) -> Vec<DocumentRow>,
    ) -> Vec<DocumentRow> {
        if let Some((cached, rows)) = self
            .0
            .iter()
            .find(|(r, _)| r.start <= range.start && r.end >= range.end)
        {
            return rows[range.start - cached.start..range.end - cached.start].to_vec();
        }
        if range.len() > 128 {
            return load(range);
        }
        let fetch = range.start
            ..range
                .end
                .saturating_add(32)
                .min(range.start.saturating_add(128))
                .min(total);
        let rows = load(fetch.clone());
        let shown = rows.iter().take(range.len()).cloned().collect();
        if self.0.len() == 3 {
            self.0.remove(0);
        }
        self.0.push((fetch, rows));
        shown
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fractional_and_adjacent_scrolls_reuse_rows_with_bounded_storage() {
        let mut cache = BodyRows::default();
        let mut loads = 0;
        let mut fetch = |range: Range<usize>| {
            loads += 1;
            range
                .map(|i| DocumentRow {
                    text: i.to_string(),
                    spans: vec![],
                    continued: false,
                })
                .collect()
        };
        assert_eq!(cache.get(10..40, 1_000_000, &mut fetch).len(), 30);
        assert_eq!(cache.get(10..40, 1_000_000, &mut fetch)[0].text, "10");
        assert_eq!(cache.get(11..41, 1_000_000, &mut fetch)[29].text, "40");
        assert_eq!(loads, 1);
        for i in (100..10_000).step_by(100) {
            cache.get(i..i + 30, 1_000_000, |r| {
                r.map(|_| DocumentRow {
                    text: String::new(),
                    spans: vec![],
                    continued: false,
                })
                .collect()
            });
        }
        assert_eq!(cache.0.len(), 3);
        assert!(cache.0.iter().map(|(_, r)| r.len()).sum::<usize>() <= 3 * 128);
        cache.get(100_000..100_128, 1_000_000, |r| {
            r.map(|i| DocumentRow {
                text: i.to_string(),
                spans: vec![],
                continued: false,
            })
            .collect()
        });
        assert!(cache.0.iter().all(|(_, r)| r.len() <= 128));
    }
}
