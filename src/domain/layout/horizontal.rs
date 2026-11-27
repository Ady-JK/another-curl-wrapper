//! Viewport selection for horizontal strips with measured, unequal item widths.
use std::ops::Range;
pub fn visible(prefix: &[f32], offset: f32, viewport: f32, overdraw: f32) -> Range<usize> {
    let count = prefix.len().saturating_sub(1);
    if count == 0 {
        return 0..0;
    }
    let viewport = viewport.max(1.);
    let offset = offset.clamp(0., (prefix[count] - viewport).max(0.));
    let left = (offset - overdraw).max(0.);
    let right = (offset + viewport.max(1.) + overdraw).max(left);
    let start = prefix
        .partition_point(|x| *x <= left)
        .saturating_sub(1)
        .min(count - 1);
    let end = prefix
        .partition_point(|x| *x < right)
        .max(start + 1)
        .min(count);
    start..end
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn overscroll_still_mounts_the_entire_clamped_viewport() {
        let prefix = [0., 100., 250., 350.];
        assert_eq!(visible(&prefix, -1_000_000., 150., 0.), 0..2);
        assert_eq!(visible(&prefix, 1_000_000., 150., 0.), 1..3);
    }
    #[test]
    fn variable_width_tabs_keep_fractional_edges_and_last_tab_reachable() {
        let p = [0., 100., 250., 350.];
        assert_eq!(visible(&p, 0., 100., 0.), 0..1);
        assert_eq!(visible(&p, 100., 100., 0.), 1..2);
        assert_eq!(visible(&p, 99.5, 100., 0.), 0..2);
        assert_eq!(visible(&p, 280., 70., 0.), 2..3);
        assert_eq!(visible(&p, 100., 100., 100.), 0..3);
        assert_eq!(visible(&[], 0., 100., 0.), 0..0);
    }
}
