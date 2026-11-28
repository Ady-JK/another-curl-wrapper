use crate::ui::theme::{rgb, rgba};
use std::ops::Range;

use gpui::{
    App, Bounds, ContentMask, Element, ElementId, ElementInputHandler, Entity, GlobalElementId,
    Hsla, InspectorElementId, IntoElement, LayoutId, PaintQuad, Pixels, Point, ShapedLine,
    SharedString, Style, TextRun, UnderlineStyle, Window, fill, point, px, relative, size,
};

use super::TextField;
use crate::ui::theme;

/// Gap kept between the caret and the edge when scrolling it into view.
const CARET_MARGIN: Pixels = px(8.0);
const CARET_WIDTH: Pixels = px(1.5);
/// Extra width painted for a selected line break, so it reads as selected.
const NEWLINE_SELECTION_WIDTH: Pixels = px(5.0);

/// How the text was laid out in the last paint. Mouse hit-testing and the input
/// method read it.
#[derive(Default)]
pub(super) struct LineLayout {
    pub bounds: Bounds<Pixels>,
    pub scroll: Point<Pixels>,
    pub line_height: Pixels,
    pub content_width: Pixels,
    pub max_scroll: gpui::Size<Pixels>,
    /// Byte offset where each line starts.
    pub line_starts: std::sync::Arc<[usize]>,
    /// Index of the first shaped line (only visible lines are shaped).
    pub first_line: usize,
    pub lines: Vec<ShapedLine>,
    /// The full real text, kept only for masked fields, to convert between the
    /// real offsets and the bullets that are drawn.
    pub masked_text: Option<String>,
}

impl LineLayout {
    fn shaped(&self, index: usize) -> Option<&ShapedLine> {
        index
            .checked_sub(self.first_line)
            .and_then(|slot| self.lines.get(slot))
    }

    fn line_end(&self, index: usize, text_len: usize) -> usize {
        match self.line_starts.get(index + 1) {
            Some(next_start) => next_start - 1,
            None => text_len,
        }
    }

    /// Byte offset nearest to a window position, clamped to the shaped lines.
    pub fn offset_at(&self, position: Point<Pixels>, text_len: usize) -> usize {
        if self.lines.is_empty() || self.line_starts.is_empty() {
            return 0;
        }
        let last_line = self.first_line + self.lines.len() - 1;
        let local_y = position.y - self.bounds.top() + self.scroll.y;
        let row = (local_y / self.line_height).floor().max(0.0) as usize;
        let index = row.clamp(self.first_line, last_line);

        let line_start = self.line_starts[index];
        let Some(shaped) = self.shaped(index) else {
            return line_start;
        };
        let x = position.x - self.bounds.left() + self.scroll.x;
        let in_line = shaped.closest_index_for_x(x);
        let in_line = match &self.masked_text {
            Some(text) => to_real(&text[line_start..self.line_end(index, text_len)], in_line),
            None => in_line,
        };
        (line_start + in_line).min(self.line_end(index, text_len))
    }

    /// Line index and x offset (within the line) of `offset`, if its line is shaped.
    pub fn position_of(&self, offset: usize) -> Option<(usize, Pixels)> {
        let index = self.line_starts.partition_point(|&start| start <= offset) - 1;
        let shaped = self.shaped(index)?;
        let start = self.line_starts[index];
        let in_line = match &self.masked_text {
            Some(text) => to_display(&text[start..offset]),
            None => offset - start,
        };
        Some((index, shaped.x_for_index(in_line)))
    }

    pub fn line_top(&self, index: usize) -> Pixels {
        self.bounds.top() - self.scroll.y + self.line_height * index as f32
    }
}

pub(super) struct TextElement {
    pub field: Entity<TextField>,
}

pub(super) struct Prepaint {
    layout: LineLayout,
    selections: Vec<PaintQuad>,
    caret: Option<PaintQuad>,
}

impl IntoElement for TextElement {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for TextElement {
    type RequestLayoutState = ();
    type PrepaintState = Prepaint;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut style = Style::default();
        style.size.width = relative(1.0).into();
        if self.field.read(cx).multiline {
            style.size.height = relative(1.0).into();
        } else {
            style.size.height = window.line_height().into();
        }
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let field = self.field.read(cx);
        let text_style = window.text_style();
        let font_size = text_style.font_size.to_pixels(window.rem_size());
        let line_height = window.line_height();

        let text = field.buffer.text();
        let cursor = field.buffer.cursor();
        let selection = field.buffer.selection();
        let focused = field.focus_handle.is_focused(window);
        let multiline = field.multiline;
        let marked = field.marked_range.clone();
        let placeholder = field.placeholder.clone();
        let reveal_cursor = field.reveal_cursor
            || (focused
                && field
                    .layout
                    .as_ref()
                    .is_some_and(|layout| layout.bounds.size != bounds.size));
        let mut scroll = field.scroll;

        let text_color: Hsla = text_style.color;
        let placeholder_color: Hsla = rgb(theme::TEXT_DIM).into();

        let line_starts = field.buffer.line_starts();
        let line_count = line_starts.len();
        let cursor_line = line_starts.partition_point(|&start| start <= cursor) - 1;

        let run_for = |len: usize, color: Hsla| TextRun {
            len,
            font: text_style.font(),
            color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };

        let masked = field.style.masked;
        let shape = |index: usize, window: &mut Window| -> ShapedLine {
            let range = line_range(&line_starts, index, text.len());
            if range.is_empty() {
                return ShapedLine::default();
            }
            if masked {
                // One bullet per character; the real text stays in the buffer.
                let shown = masked_line(&text[range]);
                let runs = [run_for(shown.len(), text_color)];
                return window.text_system().shape_line(
                    SharedString::from(shown),
                    font_size,
                    &runs,
                    None,
                );
            }
            let runs = if matches!(
                field.syntax,
                acw::domain::body::BodyMode::Json | acw::domain::body::BodyMode::Xml
            ) && range.len() <= 16 * 1024
            {
                let mut start = range.start;
                (if field.syntax == acw::domain::body::BodyMode::Xml {
                    acw::format::highlight_xml_line(&text[range.clone()])
                } else {
                    acw::format::highlight_line(&text[range.clone()])
                })
                .into_iter()
                .flat_map(|segment| {
                    use acw::format::TokenKind;
                    let color = match segment.kind {
                        TokenKind::Key => theme::JSON_KEY,
                        TokenKind::String => theme::JSON_STRING,
                        TokenKind::Number => theme::JSON_NUMBER,
                        TokenKind::Literal => theme::JSON_LITERAL,
                        TokenKind::Punct => theme::JSON_PUNCT,
                        TokenKind::Plain => theme::TEXT,
                    };
                    let end = start + segment.text.len();
                    let runs = line_runs(
                        &(start..end),
                        marked.as_ref(),
                        &run_for(end - start, rgb(color).into()),
                    );
                    start = end;
                    runs
                })
                .collect::<Vec<_>>()
            } else {
                line_runs(&range, marked.as_ref(), &run_for(range.len(), text_color))
            };
            window.text_system().shape_line(
                SharedString::from(text[range].to_owned()),
                font_size,
                &runs,
                None,
            )
        };

        // Position of `offset` inside the line as drawn (bullets when masked).
        let shown_index = |line: usize, offset: usize| -> usize {
            if masked {
                to_display(&text[line_starts[line]..offset])
            } else {
                offset - line_starts[line]
            }
        };

        // The caret's line decides horizontal and vertical scroll.
        let cursor_shaped = reveal_cursor.then(|| shape(cursor_line, window));
        let mut caret_x = cursor_shaped.as_ref().map_or(px(0.), |line| {
            line.x_for_index(shown_index(cursor_line, cursor))
        });

        if reveal_cursor {
            if caret_x - scroll.x > bounds.size.width - CARET_MARGIN {
                scroll.x = caret_x - bounds.size.width + CARET_MARGIN;
            }
            if caret_x < scroll.x {
                scroll.x = caret_x;
            }
            if multiline {
                let top = line_height * cursor_line as f32;
                let bottom = top + line_height;
                if top < scroll.y {
                    scroll.y = top;
                } else if bottom > scroll.y + bounds.size.height {
                    scroll.y = bottom - bounds.size.height;
                }
            }
        }

        let content_height = line_height * line_count as f32;
        let max_scroll_y = (content_height - bounds.size.height).max(px(0.0));
        scroll.y = if multiline {
            scroll.y.max(px(0.0)).min(max_scroll_y)
        } else {
            px(0.0)
        };

        // Shape only the lines that can be seen.
        let first_line = ((scroll.y / line_height).floor().max(0.0) as usize).min(line_count - 1);
        let last_line =
            (((scroll.y + bounds.size.height) / line_height).ceil() as usize + 1).min(line_count);

        let mut lines = Vec::with_capacity(last_line - first_line);
        if text.is_empty() {
            let runs = [run_for(placeholder.len(), placeholder_color)];
            lines.push(if placeholder.is_empty() {
                ShapedLine::default()
            } else {
                window
                    .text_system()
                    .shape_line(placeholder, font_size, &runs, None)
            });
        } else {
            for index in first_line..last_line {
                let line = if index == cursor_line {
                    cursor_shaped
                        .clone()
                        .unwrap_or_else(|| shape(index, window))
                } else {
                    shape(index, window)
                };
                if index == cursor_line {
                    caret_x = line.x_for_index(shown_index(index, cursor));
                }
                lines.push(line);
            }
        }

        let widest = lines.iter().map(|line| line.width).fold(
            if reveal_cursor {
                px(0.)
            } else {
                field.layout.as_ref().map_or(px(0.), |l| l.content_width)
            },
            |widest, width| widest.max(width),
        );
        let max_scroll_x = (widest - bounds.size.width + CARET_MARGIN).max(px(0.0));
        scroll.x = scroll.x.max(px(0.0)).min(max_scroll_x);

        #[cfg(debug_assertions)]
        crate::ui::scroll_audit::field(
            self.field.entity_id(),
            bounds,
            scroll,
            size(max_scroll_x, max_scroll_y),
            line_count,
        );
        let left = bounds.left() - scroll.x;
        let top = bounds.top() - scroll.y;

        let mut selections = Vec::new();
        if !selection.is_empty() && !text.is_empty() {
            for (slot, line) in lines.iter().enumerate() {
                let index = first_line + slot;
                let range = line_range(&line_starts, index, text.len());
                let start = selection.start.max(range.start);
                let end = selection.end.min(range.end);
                let includes_break = selection.start <= range.end
                    && selection.end > range.end
                    && index + 1 < line_count;
                if start > end || (start == end && !includes_break) {
                    continue;
                }

                let x_start = line.x_for_index(shown_index(index, start));
                let mut x_end = line.x_for_index(shown_index(index, end));
                if includes_break {
                    x_end += NEWLINE_SELECTION_WIDTH;
                }
                selections.push(fill(
                    Bounds::new(
                        point(left + x_start, top + line_height * index as f32),
                        size(x_end - x_start, line_height),
                    ),
                    rgba(theme::SELECTION),
                ));
            }
        }

        let caret =
            (focused && selection.is_empty() && (first_line..last_line).contains(&cursor_line))
                .then(|| {
                    fill(
                        Bounds::new(
                            point(left + caret_x, top + line_height * cursor_line as f32),
                            size(CARET_WIDTH, line_height),
                        ),
                        rgb(theme::TEXT),
                    )
                });

        Prepaint {
            layout: LineLayout {
                bounds,
                scroll,
                line_height,
                content_width: widest,
                max_scroll: size(max_scroll_x, max_scroll_y),
                line_starts,
                first_line,
                lines,
                masked_text: masked.then(|| text.to_owned()),
            },
            selections,
            caret,
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus_handle = self.field.read(cx).focus_handle.clone();
        window.handle_input(
            &focus_handle,
            ElementInputHandler::new(bounds, self.field.clone()),
            cx,
        );

        let selections = std::mem::take(&mut prepaint.selections);
        let caret = prepaint.caret.take();
        let layout = &prepaint.layout;

        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            for selection in selections {
                window.paint_quad(selection);
            }
            for (slot, line) in layout.lines.iter().enumerate() {
                let index = layout.first_line + slot;
                let origin = point(bounds.left() - layout.scroll.x, layout.line_top(index));
                // A line that cannot be painted is skipped; there is nothing to recover.
                line.paint(origin, layout.line_height, window, cx).ok();
            }
            if let Some(caret) = caret {
                window.paint_quad(caret);
            }
        });

        let layout = std::mem::take(&mut prepaint.layout);
        self.field.update(cx, |field, _| {
            field.scroll = layout.scroll;
            field.reveal_cursor = false;
            field.layout = Some(layout);
        });
    }
}

/// Byte offset where each line starts. Always has at least one entry.
#[cfg(test)]
fn line_starts(text: &str) -> Vec<usize> {
    let mut starts = vec![0];
    starts.extend(
        text.bytes()
            .enumerate()
            .filter(|(_, byte)| *byte == b'\n')
            .map(|(index, _)| index + 1),
    );
    starts
}

/// Byte range of line `index`, without its line break.
/// What a masked field draws for each character.
const BULLET: char = '•';

/// The text a masked line is drawn as: one bullet per character.
fn masked_line(line: &str) -> String {
    BULLET.to_string().repeat(line.chars().count())
}

/// Byte position in the drawn bullets of the end of `real_prefix` (the real text
/// before some offset).
fn to_display(real_prefix: &str) -> usize {
    real_prefix.chars().count() * BULLET.len_utf8()
}

/// Real byte offset in `line` of the character drawn at bullet byte `display`.
fn to_real(line: &str, display: usize) -> usize {
    line.char_indices()
        .nth(display / BULLET.len_utf8())
        .map_or(line.len(), |(offset, _)| offset)
}

fn line_range(line_starts: &[usize], index: usize, text_len: usize) -> Range<usize> {
    let start = line_starts[index];
    let end = line_starts
        .get(index + 1)
        .map_or(text_len, |next_start| next_start - 1);
    start..end
}

/// Text runs for one line, underlining the part inside an input-method composition.
fn line_runs(line: &Range<usize>, marked: Option<&Range<usize>>, base: &TextRun) -> Vec<TextRun> {
    let Some(marked) = marked else {
        return vec![base.clone()];
    };
    let start = marked.start.clamp(line.start, line.end) - line.start;
    let end = marked.end.clamp(line.start, line.end) - line.start;
    if start >= end {
        return vec![base.clone()];
    }

    [
        TextRun {
            len: start,
            ..base.clone()
        },
        TextRun {
            len: end - start,
            underline: Some(UnderlineStyle {
                color: Some(base.color),
                thickness: px(1.0),
                wavy: false,
            }),
            ..base.clone()
        },
        TextRun {
            len: base.len - end,
            ..base.clone()
        },
    ]
    .into_iter()
    .filter(|run| run.len > 0)
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_masked_line_has_one_bullet_per_character_not_per_byte() {
        assert_eq!(masked_line("abc"), "•••");
        assert_eq!(masked_line("pä😀"), "•••");
        assert_eq!(masked_line(""), "");
    }

    #[test]
    fn real_and_drawn_offsets_convert_both_ways_on_multibyte_text() {
        let line = "aä😀z"; // 1, 2, 4, and 1 bytes
        for (characters, real_offset) in [(0, 0), (1, 1), (2, 3), (3, 7), (4, 8)] {
            let prefix = &line[..real_offset];
            let display = to_display(prefix);
            assert_eq!(display, characters * BULLET.len_utf8());
            assert_eq!(
                to_real(line, display),
                real_offset,
                "{characters} characters in"
            );
        }
    }

    #[test]
    fn a_click_past_the_last_bullet_lands_at_the_end_of_the_text() {
        assert_eq!(to_real("secret", 1000), "secret".len());
        assert_eq!(to_real("", 0), 0);
    }

    #[test]
    fn line_starts_follow_line_breaks() {
        assert_eq!(line_starts(""), vec![0]);
        assert_eq!(line_starts("a\nbc\n"), vec![0, 2, 5]);
    }

    #[test]
    fn line_range_excludes_the_line_break() {
        let starts = line_starts("a\nbc\n");
        assert_eq!(line_range(&starts, 0, 5), 0..1);
        assert_eq!(line_range(&starts, 1, 5), 2..4);
        assert_eq!(line_range(&starts, 2, 5), 5..5);
    }
}
