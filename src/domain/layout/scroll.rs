//! Keep pixel coordinates small while navigating arbitrarily tall documents.
pub const SCROLL_WINDOW_ROWS: usize = 8_192;
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct VirtualRows {
    pub start: usize,
    pub total: usize,
}
impl VirtualRows {
    pub fn len(&self) -> usize {
        self.total
            .saturating_sub(self.start)
            .min(SCROLL_WINDOW_ROWS)
    }
    pub fn is_empty(&self) -> bool {
        self.total == 0
    }
    pub fn locate(&mut self, row: usize) -> usize {
        let row = row.min(self.total.saturating_sub(1));
        if row < self.start || row >= self.start + self.len() {
            self.start = row
                .saturating_sub(SCROLL_WINDOW_ROWS / 2)
                .min(self.total.saturating_sub(SCROLL_WINDOW_ROWS));
        }
        row.saturating_sub(self.start)
    }
    pub fn rebase(&mut self, offset: f64, height: f64) -> Option<f64> {
        if height <= 0. || !height.is_finite() || !offset.is_finite() || self.is_empty() {
            return None;
        }
        let local = (offset.max(0.) / height).floor() as usize;
        let global = self.start.saturating_add(local).min(self.total - 1);
        if (local < SCROLL_WINDOW_ROWS / 4 && self.start > 0)
            || (local > SCROLL_WINDOW_ROWS * 3 / 4 && self.start + self.len() < self.total)
        {
            let new = global
                .saturating_sub(SCROLL_WINDOW_ROWS / 2)
                .min(self.total.saturating_sub(SCROLL_WINDOW_ROWS));
            if new != self.start {
                let pixels = (global - new) as f64 * height + offset.max(0.) % height;
                self.start = new;
                return Some(pixels);
            }
        }
        None
    }
    pub fn top(&self, offset: f64, height: f64) -> f64 {
        if height <= 0. {
            return self.start as f64;
        }
        (self.start as f64 + offset.max(0.) / height).min(self.total.saturating_sub(1) as f64)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn huge_documents_rebase_without_losing_fractional_position() {
        let mut rows = VirtualRows {
            start: 0,
            total: 134_000_002,
        };
        let local = rows.locate(110_000_000);
        assert!(rows.len() <= SCROLL_WINDOW_ROWS);
        let before = rows.top((local as f64 + 12_000.25) * 25., 25.);
        let offset = rows.rebase((local as f64 + 12_000.25) * 25., 25.).unwrap();
        assert_eq!(rows.top(offset, 25.), before);
        assert!(offset < SCROLL_WINDOW_ROWS as f64 * 25.);
        rows.locate(rows.total - 1);
        assert_eq!(rows.start + rows.len(), rows.total);
        assert_eq!(rows.locate(0), 0);
        assert_eq!(rows.start, 0);
    }
    #[test]
    fn empty_small_and_invalid_geometry_stay_bounded() {
        let mut rows = VirtualRows::default();
        assert_eq!(rows.locate(12), 0);
        assert!(rows.rebase(3., 0.).is_none());
        rows.total = 3;
        assert_eq!(rows.len(), 3);
        assert_eq!(rows.locate(1000), 2);
        assert_eq!(rows.rebase(24., 20.), None);
        assert_eq!(rows.rebase(f64::NAN, 20.), None);
    }
}

/// Single-line editors leave predominantly vertical wheel gestures to their panel.
pub fn field_accepts_wheel(multiline: bool, dx: f64, dy: f64) -> bool {
    multiline || dx.abs() >= dy.abs()
}
#[cfg(test)]
mod wheel_tests {
    use super::*;
    #[test]
    fn single_line_fields_pass_vertical_trackpad_jitter_to_the_parent() {
        assert!(!field_accepts_wheel(false, 1.5, -12.5));
        assert!(!field_accepts_wheel(false, 0., -0.25));
        assert!(field_accepts_wheel(false, -12.5, 1.5));
        assert!(field_accepts_wheel(true, 1.5, -12.5));
    }
}
