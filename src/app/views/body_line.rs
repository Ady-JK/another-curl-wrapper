//! Bound shaping horizontally as well as vertically for long ASCII/monospace rows.
use crate::ui::theme::{self, rgb, rgba};
use acw::format::{DocumentRow, TokenKind};
use gpui::{AnyElement, HighlightStyle, Pixels, StyledText, div, prelude::*, px};
#[derive(Clone, Copy)]
pub(super) struct PaintWindow {
    pub start: usize,
    pub columns: usize,
    pub advance: Pixels,
}
fn crop_ascii(row: DocumentRow, window: Option<PaintWindow>) -> (DocumentRow, Pixels) {
    let Some(window) = window.filter(|_| row.text.bytes().all(|b| (32..=126).contains(&b))) else {
        return (row, px(0.));
    };
    let start = window.start.min(row.text.len());
    let end = start.saturating_add(window.columns).min(row.text.len());
    let text = row.text[start..end].to_owned();
    let spans = row
        .spans
        .into_iter()
        .filter_map(|(range, kind)| {
            let lo = range.start.max(start);
            let hi = range.end.min(end);
            (lo < hi).then(|| (lo - start..hi - start, kind))
        })
        .collect();
    (
        DocumentRow {
            text,
            spans,
            continued: row.continued,
        },
        window.advance * start,
    )
}
pub(super) fn body_line(
    row: DocumentRow,
    index: usize,
    gutter: Pixels,
    width: Pixels,
    crop: Option<PaintWindow>,
    found: bool,
    current: bool,
    cursor: bool,
) -> AnyElement {
    let (row, left) = crop_ascii(row, crop);
    let text =
        StyledText::new(row.text).with_highlights(row.spans.into_iter().map(|(range, kind)| {
            (
                range,
                HighlightStyle {
                    color: Some(rgb(token_color(kind)).into()),
                    ..Default::default()
                },
            )
        }));
    div()
        .relative()
        .h(theme::editor_line_height())
        .w(width)
        .font_family(theme::font_mono())
        .text_size(theme::editor_size())
        .line_height(theme::editor_line_height())
        .whitespace_nowrap()
        .when(found, |s| s.bg(rgba(theme::FIND_LINE)))
        .when(current, |s| s.bg(rgba(theme::FIND_CURRENT)))
        .when(cursor && !current, |s| s.bg(rgb(theme::BG_HOVER)))
        .child(
            div()
                .absolute()
                .left_0()
                .top_0()
                .w(gutter)
                .pr_3()
                .text_right()
                .text_color(rgb(theme::TEXT_DIM))
                .child(if row.continued {
                    "↪".into()
                } else {
                    (index + 1).to_string()
                }),
        )
        .child(div().absolute().left(gutter + left).top_0().child(text))
        .into_any_element()
}
fn token_color(kind: TokenKind) -> u32 {
    match kind {
        TokenKind::Key => theme::JSON_KEY,
        TokenKind::String => theme::JSON_STRING,
        TokenKind::Number => theme::JSON_NUMBER,
        TokenKind::Literal => theme::JSON_LITERAL,
        TokenKind::Punct => theme::JSON_PUNCT,
        TokenKind::Plain => theme::TEXT,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn horizontal_window_keeps_token_colors_and_exact_pixel_origin() {
        let row = DocumentRow {
            text: "\"key\": \"value\"".into(),
            spans: vec![
                (0..5, TokenKind::Key),
                (5..6, TokenKind::Punct),
                (7..14, TokenKind::String),
            ],
            continued: false,
        };
        let (shown, left) = crop_ascii(
            row,
            Some(PaintWindow {
                start: 9,
                columns: 3,
                advance: px(8.),
            }),
        );
        assert_eq!(shown.text, "alu");
        assert_eq!(shown.spans, vec![(0..3, TokenKind::String)]);
        assert_eq!(left, px(72.));
    }
    #[test]
    fn unicode_and_non_fixed_fonts_keep_full_safe_shaping() {
        for window in [
            None,
            Some(PaintWindow {
                start: 100,
                columns: 2,
                advance: px(8.),
            }),
        ] {
            let row = DocumentRow {
                text: "☕é字".into(),
                spans: vec![(0..8, TokenKind::String)],
                continued: true,
            };
            let (shown, left) = crop_ascii(row, window);
            assert_eq!(shown.text, "☕é字");
            assert_eq!(left, px(0.));
        }
    }
}
