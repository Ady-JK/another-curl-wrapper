//! Cursor, selection, and editing rules for text fields. Pure logic with no GPUI
//! types, so every rule is unit-tested. Offsets are byte offsets on char boundaries.

use std::{
    ops::Range,
    sync::{Arc, OnceLock},
};

use unicode_segmentation::UnicodeSegmentation;

#[derive(Debug, Clone, Default)]
pub struct TextBuffer {
    text: String,
    line_index: OnceLock<Arc<[usize]>>,
    cursor: usize,
    anchor: usize,
    /// Column kept while moving up and down across lines of different length.
    goal_column: Option<usize>,
}

impl TextBuffer {
    pub fn new(text: impl Into<String>) -> Self {
        let text = text.into();
        let end = text.len();
        Self {
            text,
            line_index: OnceLock::new(),
            cursor: end,
            anchor: end,
            goal_column: None,
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    pub fn len(&self) -> usize {
        self.text.len()
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn anchor(&self) -> usize {
        self.anchor
    }

    /// The selected range in ascending order; empty when there is no selection.
    pub fn selection(&self) -> Range<usize> {
        self.cursor.min(self.anchor)..self.cursor.max(self.anchor)
    }

    pub fn has_selection(&self) -> bool {
        self.cursor != self.anchor
    }

    pub fn selected_text(&self) -> &str {
        &self.text[self.selection()]
    }

    /// Replaces all text and puts the cursor at the end.
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
        self.line_index.take();
        let end = self.text.len();
        self.cursor = end;
        self.anchor = end;
        self.goal_column = None;
    }

    pub fn set_selection(&mut self, anchor: usize, cursor: usize) {
        self.anchor = self.clamp(anchor);
        self.cursor = self.clamp(cursor);
        self.goal_column = None;
    }

    /// Moves the cursor; with `extend` the selection grows from its anchor.
    pub fn move_to(&mut self, offset: usize, extend: bool) {
        self.cursor = self.clamp(offset);
        if !extend {
            self.anchor = self.cursor;
        }
        self.goal_column = None;
    }

    pub fn select_all(&mut self) {
        self.anchor = 0;
        self.cursor = self.text.len();
        self.goal_column = None;
    }

    /// Replaces `range` with `text` as-is and puts the cursor after it.
    pub fn replace_range(&mut self, range: Range<usize>, text: &str) {
        let start = self.clamp(range.start);
        let end = self.clamp(range.end).max(start);
        self.text.replace_range(start..end, text);
        self.line_index.take();
        self.cursor = start + text.len();
        self.anchor = self.cursor;
        self.goal_column = None;
    }

    /// Types `text` over the selection. Single-line buffers turn line breaks and
    /// tabs into spaces; control characters are always dropped. Returns whether
    /// the text changed.
    pub fn insert(&mut self, text: &str, multiline: bool) -> bool {
        self.replace_sanitized(self.selection(), text, multiline)
    }

    /// Like [`Self::insert`], but over an explicit `range` (used by input methods).
    pub fn replace_sanitized(&mut self, range: Range<usize>, text: &str, multiline: bool) -> bool {
        let clean = sanitize(text, multiline);
        if clean.is_empty() && range.is_empty() {
            return false;
        }
        self.replace_range(range, &clean);
        true
    }

    /// Selects the word (or run of spaces and symbols) around `offset`.
    pub fn select_word(&mut self, offset: usize) {
        let offset = self.clamp(offset);
        let after = self.text[offset..].chars().next();
        let before = self.text[..offset].chars().next_back();
        let Some(pivot) = after.filter(|character| *character != '\n').or(before) else {
            return;
        };
        let want_word = is_word_char(pivot);

        let mut start = offset;
        for (index, character) in self.text[..offset].char_indices().rev() {
            if character == '\n' || is_word_char(character) != want_word {
                break;
            }
            start = index;
        }
        let mut end = offset;
        for (index, character) in self.text[offset..].char_indices() {
            if character == '\n' || is_word_char(character) != want_word {
                break;
            }
            end = offset + index + character.len_utf8();
        }

        self.anchor = start;
        self.cursor = end;
        self.goal_column = None;
    }

    /// Selects the whole line containing `offset`, without its line break.
    pub fn select_line(&mut self, offset: usize) {
        self.anchor = self.line_start(offset);
        self.cursor = self.line_end(offset);
        self.goal_column = None;
    }

    /// Deletes the selection, or the character before the cursor.
    pub fn backspace(&mut self) -> bool {
        if self.has_selection() {
            self.replace_range(self.selection(), "");
            return true;
        }
        let start = self.previous_boundary(self.cursor);
        if start == self.cursor {
            return false;
        }
        self.replace_range(start..self.cursor, "");
        true
    }

    /// Deletes the selection, or the character after the cursor.
    pub fn delete_forward(&mut self) -> bool {
        if self.has_selection() {
            self.replace_range(self.selection(), "");
            return true;
        }
        let end = self.next_boundary(self.cursor);
        if end == self.cursor {
            return false;
        }
        self.replace_range(self.cursor..end, "");
        true
    }

    pub fn move_left(&mut self, extend: bool) {
        if !extend && self.has_selection() {
            self.move_to(self.selection().start, false);
        } else {
            self.move_to(self.previous_boundary(self.cursor), extend);
        }
    }

    pub fn move_right(&mut self, extend: bool) {
        if !extend && self.has_selection() {
            self.move_to(self.selection().end, false);
        } else {
            self.move_to(self.next_boundary(self.cursor), extend);
        }
    }

    pub fn move_word_left(&mut self, extend: bool) {
        self.move_to(self.word_left(self.cursor), extend);
    }

    pub fn move_word_right(&mut self, extend: bool) {
        self.move_to(self.word_right(self.cursor), extend);
    }

    pub fn move_line_start(&mut self, extend: bool) {
        self.move_to(self.line_start(self.cursor), extend);
    }

    pub fn move_line_end(&mut self, extend: bool) {
        self.move_to(self.line_end(self.cursor), extend);
    }

    pub fn move_up(&mut self, extend: bool) {
        let column = self.goal_column.unwrap_or_else(|| self.column(self.cursor));
        let line_start = self.line_start(self.cursor);
        let target = if line_start == 0 {
            0
        } else {
            let previous_start = self.line_start(line_start - 1);
            self.offset_at_column(previous_start, column)
        };
        self.move_vertically(target, column, extend);
    }

    pub fn move_down(&mut self, extend: bool) {
        let column = self.goal_column.unwrap_or_else(|| self.column(self.cursor));
        let line_end = self.line_end(self.cursor);
        let target = if line_end == self.text.len() {
            self.text.len()
        } else {
            self.offset_at_column(line_end + 1, column)
        };
        self.move_vertically(target, column, extend);
    }

    pub fn line_count(&self) -> usize {
        self.line_starts().len()
    }

    pub fn lines(&self) -> impl Iterator<Item = &str> {
        self.text.split('\n')
    }

    /// Shared byte offsets, rebuilt only when the contents change.
    pub fn line_starts(&self) -> Arc<[usize]> {
        self.line_index
            .get_or_init(|| {
                std::iter::once(0)
                    .chain(
                        self.text
                            .bytes()
                            .enumerate()
                            .filter_map(|(i, b)| (b == b'\n').then_some(i + 1)),
                    )
                    .collect()
            })
            .clone()
    }

    /// Offset of the first character of the line containing `offset`.
    pub fn line_start(&self, offset: usize) -> usize {
        let offset = self.clamp(offset);
        self.text[..offset].rfind('\n').map_or(0, |index| index + 1)
    }

    /// Offset just before the line break (or end of text) of the line containing `offset`.
    pub fn line_end(&self, offset: usize) -> usize {
        let offset = self.clamp(offset);
        self.text[offset..]
            .find('\n')
            .map_or(self.text.len(), |index| offset + index)
    }

    pub fn offset_to_utf16(&self, offset: usize) -> usize {
        self.text[..self.clamp(offset)].encode_utf16().count()
    }

    pub fn offset_from_utf16(&self, utf16_offset: usize) -> usize {
        let mut units = 0;
        for (index, character) in self.text.char_indices() {
            if units >= utf16_offset {
                return index;
            }
            units += character.len_utf16();
        }
        self.text.len()
    }

    fn move_vertically(&mut self, target: usize, column: usize, extend: bool) {
        self.cursor = target;
        if !extend {
            self.anchor = target;
        }
        self.goal_column = Some(column);
    }

    fn column(&self, offset: usize) -> usize {
        let start = self.line_start(offset);
        self.text[start..offset].graphemes(true).count()
    }

    fn offset_at_column(&self, line_start: usize, column: usize) -> usize {
        let line_end = self.line_end(line_start);
        self.text[line_start..line_end]
            .grapheme_indices(true)
            .nth(column)
            .map_or(line_end, |(index, _)| line_start + index)
    }

    fn previous_boundary(&self, offset: usize) -> usize {
        self.text[..offset]
            .grapheme_indices(true)
            .next_back()
            .map_or(0, |(index, _)| index)
    }

    fn next_boundary(&self, offset: usize) -> usize {
        self.text[offset..]
            .graphemes(true)
            .next()
            .map_or(self.text.len(), |grapheme| offset + grapheme.len())
    }

    fn word_left(&self, offset: usize) -> usize {
        let mut target = offset;
        let mut chars = self.text[..offset].char_indices().rev().peekable();
        while let Some(&(index, character)) = chars.peek() {
            if is_word_char(character) {
                break;
            }
            target = index;
            chars.next();
        }
        while let Some(&(index, character)) = chars.peek() {
            if !is_word_char(character) {
                break;
            }
            target = index;
            chars.next();
        }
        target
    }

    fn word_right(&self, offset: usize) -> usize {
        let mut target = offset;
        let mut chars = self.text[offset..].char_indices().peekable();
        while let Some(&(index, character)) = chars.peek() {
            if is_word_char(character) {
                break;
            }
            target = offset + index + character.len_utf8();
            chars.next();
        }
        while let Some(&(index, character)) = chars.peek() {
            if !is_word_char(character) {
                break;
            }
            target = offset + index + character.len_utf8();
            chars.next();
        }
        target
    }

    /// Largest char boundary at or below `offset`.
    fn clamp(&self, offset: usize) -> usize {
        let mut offset = offset.min(self.text.len());
        while !self.text.is_char_boundary(offset) {
            offset -= 1;
        }
        offset
    }
}

fn is_word_char(character: char) -> bool {
    character.is_alphanumeric() || character == '_'
}

fn sanitize(text: &str, multiline: bool) -> String {
    text.replace("\r\n", "\n")
        .replace('\r', "\n")
        .chars()
        .filter_map(|character| match character {
            '\n' | '\t' if !multiline => Some(' '),
            '\n' | '\t' => Some(character),
            other if other.is_control() => None,
            other => Some(other),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_index_is_shared_until_text_changes() {
        let mut buffer = TextBuffer::new("é\nsecond\n");
        let first = buffer.line_starts();
        assert_eq!(&*first, &[0, 3, 10]);
        buffer.move_to(3, false);
        buffer.select_all();
        assert!(std::sync::Arc::ptr_eq(&first, &buffer.line_starts()));
        buffer.replace_range(0..3, "");
        assert!(!std::sync::Arc::ptr_eq(&first, &buffer.line_starts()));
        assert_eq!(&*buffer.line_starts(), &[0, 7]);
        buffer.set_text("");
        assert_eq!(&*buffer.line_starts(), &[0]);
    }

    #[test]
    fn typing_appends_at_the_cursor() {
        let mut buffer = TextBuffer::new("ab");
        buffer.move_to(1, false);
        assert!(buffer.insert("X", false));
        assert_eq!(buffer.text(), "aXb");
        assert_eq!(buffer.cursor(), 2);
    }

    #[test]
    fn typing_over_a_selection_replaces_it() {
        let mut buffer = TextBuffer::new("hello world");
        buffer.select_all();
        buffer.insert("hi", false);
        assert_eq!(buffer.text(), "hi");
    }

    #[test]
    fn empty_input_without_selection_is_not_a_change() {
        let mut buffer = TextBuffer::new("a");
        assert!(!buffer.insert("\u{7}", false));
        assert_eq!(buffer.text(), "a");
    }

    #[test]
    fn single_line_input_flattens_line_breaks_and_tabs() {
        let mut buffer = TextBuffer::new("");
        buffer.insert("a\r\nb\tc", false);
        assert_eq!(buffer.text(), "a b c");
    }

    #[test]
    fn multiline_input_keeps_line_breaks_and_tabs() {
        let mut buffer = TextBuffer::new("");
        buffer.insert("a\r\nb\tc", true);
        assert_eq!(buffer.text(), "a\nb\tc");
    }

    #[test]
    fn backspace_removes_a_whole_grapheme() {
        let mut buffer = TextBuffer::new("ae\u{301}");
        assert!(buffer.backspace());
        assert_eq!(buffer.text(), "a");
    }

    #[test]
    fn backspace_at_the_start_changes_nothing() {
        let mut buffer = TextBuffer::new("a");
        buffer.move_to(0, false);
        assert!(!buffer.backspace());
        assert_eq!(buffer.text(), "a");
    }

    #[test]
    fn delete_forward_removes_the_next_character() {
        let mut buffer = TextBuffer::new("abc");
        buffer.move_to(1, false);
        assert!(buffer.delete_forward());
        assert_eq!(buffer.text(), "ac");
        assert_eq!(buffer.cursor(), 1);
    }

    #[test]
    fn delete_forward_at_the_end_changes_nothing() {
        let mut buffer = TextBuffer::new("abc");
        assert!(!buffer.delete_forward());
    }

    #[test]
    fn backspace_deletes_the_selection_only() {
        let mut buffer = TextBuffer::new("abcd");
        buffer.set_selection(1, 3);
        assert!(buffer.backspace());
        assert_eq!(buffer.text(), "ad");
    }

    #[test]
    fn left_collapses_a_selection_to_its_start() {
        let mut buffer = TextBuffer::new("abcd");
        buffer.set_selection(1, 3);
        buffer.move_left(false);
        assert_eq!(buffer.selection(), 1..1);
    }

    #[test]
    fn right_collapses_a_selection_to_its_end() {
        let mut buffer = TextBuffer::new("abcd");
        buffer.set_selection(1, 3);
        buffer.move_right(false);
        assert_eq!(buffer.selection(), 3..3);
    }

    #[test]
    fn shift_arrows_grow_the_selection_from_the_anchor() {
        let mut buffer = TextBuffer::new("abcd");
        buffer.move_to(1, false);
        buffer.move_right(true);
        buffer.move_right(true);
        assert_eq!(buffer.selection(), 1..3);
        assert_eq!(buffer.selected_text(), "bc");
        buffer.move_left(true);
        assert_eq!(buffer.selected_text(), "b");
    }

    #[test]
    fn moving_across_multibyte_characters_stays_on_boundaries() {
        let mut buffer = TextBuffer::new("é日x");
        buffer.move_to(0, false);
        buffer.move_right(false);
        assert_eq!(buffer.cursor(), "é".len());
        buffer.move_right(false);
        assert_eq!(buffer.cursor(), "é日".len());
    }

    #[test]
    fn mouse_offsets_inside_a_character_snap_back() {
        let mut buffer = TextBuffer::new("é");
        buffer.move_to(1, false);
        assert_eq!(buffer.cursor(), 0);
    }

    #[test]
    fn home_and_end_stay_on_the_current_line() {
        let mut buffer = TextBuffer::new("one\ntwo\nthree");
        buffer.move_to(5, false); // inside "two"
        buffer.move_line_start(false);
        assert_eq!(buffer.cursor(), 4);
        buffer.move_line_end(false);
        assert_eq!(buffer.cursor(), 7);
    }

    #[test]
    fn vertical_movement_keeps_the_column_across_short_lines() {
        let mut buffer = TextBuffer::new("abcdef\nab\nabcdef");
        buffer.move_to(5, false); // column 5 on line 1
        buffer.move_down(false);
        assert_eq!(buffer.cursor(), 9); // end of the short line
        buffer.move_down(false);
        assert_eq!(buffer.cursor(), 10 + 5); // column 5 again
        buffer.move_up(false);
        buffer.move_up(false);
        assert_eq!(buffer.cursor(), 5);
    }

    #[test]
    fn up_from_the_first_line_goes_to_the_start_and_down_from_the_last_to_the_end() {
        let mut buffer = TextBuffer::new("ab\ncd");
        buffer.move_to(1, false);
        buffer.move_up(false);
        assert_eq!(buffer.cursor(), 0);
        buffer.move_to(4, false);
        buffer.move_down(false);
        assert_eq!(buffer.cursor(), buffer.len());
    }

    #[test]
    fn word_movement_skips_punctuation_and_words() {
        let mut buffer = TextBuffer::new("http://host/path");
        buffer.move_to(0, false);
        buffer.move_word_right(false);
        assert_eq!(buffer.cursor(), 4); // after "http"
        buffer.move_word_right(false);
        assert_eq!(buffer.cursor(), 11); // after "host"
        buffer.move_word_left(false);
        assert_eq!(buffer.cursor(), 7); // before "host"
    }

    #[test]
    fn lines_and_line_count_follow_line_breaks() {
        let buffer = TextBuffer::new("a\n\nb");
        assert_eq!(buffer.line_count(), 3);
        assert_eq!(buffer.lines().collect::<Vec<_>>(), vec!["a", "", "b"]);
    }

    #[test]
    fn utf16_offsets_round_trip_for_non_bmp_characters() {
        let buffer = TextBuffer::new("a😀b");
        let after_emoji = "a😀".len();
        assert_eq!(buffer.offset_to_utf16(after_emoji), 3);
        assert_eq!(buffer.offset_from_utf16(3), after_emoji);
    }

    #[test]
    fn replace_range_puts_the_cursor_after_the_new_text() {
        let mut buffer = TextBuffer::new("abcd");
        buffer.replace_range(1..3, "XYZ");
        assert_eq!(buffer.text(), "aXYZd");
        assert_eq!(buffer.cursor(), 4);
    }

    #[test]
    fn replace_sanitized_cleans_text_over_an_explicit_range() {
        let mut buffer = TextBuffer::new("abcd");
        assert!(buffer.replace_sanitized(1..3, "x\ny", false));
        assert_eq!(buffer.text(), "ax yd");
    }

    #[test]
    fn select_word_picks_the_word_under_the_offset() {
        let mut buffer = TextBuffer::new("foo bar_baz qux");
        buffer.select_word(6);
        assert_eq!(buffer.selected_text(), "bar_baz");
    }

    #[test]
    fn select_word_on_spaces_picks_the_run_of_spaces() {
        let mut buffer = TextBuffer::new("a   b");
        buffer.select_word(2);
        assert_eq!(buffer.selected_text(), "   ");
    }

    #[test]
    fn select_line_stops_at_line_breaks() {
        let mut buffer = TextBuffer::new("one\ntwo\nthree");
        buffer.select_line(5);
        assert_eq!(buffer.selected_text(), "two");
    }
}
