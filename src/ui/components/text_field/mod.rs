//! A text field used for the URL, header and param cells, search, and the body
//! editor. Editing rules live in `acw::text::TextBuffer`; this module connects
//! them to GPUI: focus, key actions, mouse, clipboard, input methods, and painting.
//!
//! The structure follows GPUI's own `input` example (Apache-2.0), extended with
//! multi-line text, scrolling, and word/line selection.

mod actions;
mod element;
mod input_handler;

use std::ops::Range;

use acw::text::TextBuffer;
use gpui::{
    App, ClipboardItem, Context, CursorStyle, EventEmitter, FocusHandle, Focusable, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, Render, ScrollWheelEvent,
    SharedString, Window, div, point, prelude::*, px,
};

use self::actions::{
    Backspace, Copy, Cut, Delete, Down, End, Enter, Home, Left, Paste, Right, SelectAll,
    SelectDown, SelectEnd, SelectHome, SelectLeft, SelectRight, SelectUp, SelectWordLeft,
    SelectWordRight, Up, WordLeft, WordRight,
};
use self::element::{LineLayout, TextElement};
use crate::ui::theme;

pub use self::actions::bind_keys;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextFieldEvent {
    /// The user changed the text. Programmatic `set_text` does not emit this.
    Changed,
    /// The field lost focus; numeric preferences commit their pending text.
    Blurred,
    CursorMoved,
    /// Enter was pressed in a single-line field.
    Submit,
    /// Up or Down was pressed in a single-line field, for lists that sit under it.
    Previous,
    Next,
}

#[derive(Debug, Clone, Copy)]
pub struct TextFieldStyle {
    pub font_size: Pixels,
    pub line_height: Pixels,
    pub mono: bool,
    /// Draw a bullet for every character, and refuse to copy the text.
    pub masked: bool,
}

impl TextFieldStyle {
    /// Proportional text, for names and search.
    pub fn body() -> Self {
        Self {
            font_size: px(13.0),
            line_height: px(20.0),
            mono: false,
            masked: false,
        }
    }

    /// Monospace text, for URLs, headers, and bodies.
    pub fn mono() -> Self {
        Self {
            font_size: px(12.5),
            line_height: px(20.0),
            mono: true,
            masked: false,
        }
    }

    /// Monospace bullets, for passwords and tokens.
    pub fn secret() -> Self {
        Self {
            masked: true,
            ..Self::mono()
        }
    }
}

pub struct TextField {
    focus_handle: FocusHandle,
    buffer: TextBuffer,
    placeholder: SharedString,
    multiline: bool,
    style: TextFieldStyle,
    /// Input-method composition in progress, as a byte range.
    marked_range: Option<Range<usize>>,
    /// How far the text is scrolled; never negative.
    scroll: Point<Pixels>,
    /// Scroll the caret into view on the next paint.
    reveal_cursor: bool,
    layout: Option<LineLayout>,
    is_selecting: bool,
    font_revision: u64,
    revision: u64,
    syntax: acw::domain::body::BodyMode,
    blur_subscription: Option<gpui::Subscription>,
}

impl EventEmitter<TextFieldEvent> for TextField {}

impl Focusable for TextField {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl TextField {
    pub fn new(
        multiline: bool,
        placeholder: impl Into<SharedString>,
        style: TextFieldStyle,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            buffer: TextBuffer::default(),
            placeholder: placeholder.into(),
            multiline,
            style,
            marked_range: None,
            scroll: point(px(0.0), px(0.0)),
            reveal_cursor: false,
            layout: None,
            is_selecting: false,
            font_revision: 0,
            revision: 0,
            syntax: Default::default(),
            blur_subscription: None,
        }
    }

    pub fn text(&self) -> &str {
        self.buffer.text()
    }

    /// Replaces the text without emitting `Changed` (the caller already knows).
    /// Shows bullets instead of text (or the text again). Used by the Show button.
    pub fn set_masked(&mut self, masked: bool, cx: &mut Context<Self>) {
        if self.style.masked == masked {
            return;
        }
        self.style.masked = masked;
        cx.notify();
    }

    pub fn set_text(&mut self, text: &str, cx: &mut Context<Self>) {
        self.revision += 1;
        self.buffer.set_text(text);
        self.marked_range = None;
        self.reveal_cursor = true;
        cx.notify();
    }

    pub fn cursor(&self) -> usize {
        self.buffer.cursor()
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn set_syntax(&mut self, mode: acw::domain::body::BodyMode, cx: &mut Context<Self>) {
        if self.syntax != mode {
            self.syntax = mode;
            cx.notify();
        }
    }
    pub fn replace_range(&mut self, range: Range<usize>, text: &str, cx: &mut Context<Self>) {
        self.marked_range = None;
        self.buffer.replace_range(range, text);
        self.edited(true, cx);
    }
    pub fn focus(&self, window: &mut Window) {
        window.focus(&self.focus_handle);
    }

    pub fn is_focused(&self, window: &Window) -> bool {
        self.focus_handle.is_focused(window)
    }

    fn moved(&mut self, cx: &mut Context<Self>) {
        cx.emit(TextFieldEvent::CursorMoved);
        self.reveal_cursor = true;
        cx.notify();
    }

    fn edited(&mut self, changed: bool, cx: &mut Context<Self>) {
        self.reveal_cursor = true;
        if changed {
            self.revision += 1;
            cx.emit(TextFieldEvent::Changed);
        }
        cx.notify();
    }

    // Key actions.

    fn backspace(&mut self, _: &Backspace, _: &mut Window, cx: &mut Context<Self>) {
        let changed = self.buffer.backspace();
        self.edited(changed, cx);
    }

    fn delete(&mut self, _: &Delete, _: &mut Window, cx: &mut Context<Self>) {
        let changed = self.buffer.delete_forward();
        self.edited(changed, cx);
    }

    fn enter(&mut self, _: &Enter, _: &mut Window, cx: &mut Context<Self>) {
        if self.multiline {
            let changed = self.buffer.insert("\n", true);
            self.edited(changed, cx);
        } else {
            cx.emit(TextFieldEvent::Submit);
        }
    }

    fn left(&mut self, _: &Left, _: &mut Window, cx: &mut Context<Self>) {
        self.buffer.move_left(false);
        self.moved(cx);
    }

    fn right(&mut self, _: &Right, _: &mut Window, cx: &mut Context<Self>) {
        self.buffer.move_right(false);
        self.moved(cx);
    }

    fn select_left(&mut self, _: &SelectLeft, _: &mut Window, cx: &mut Context<Self>) {
        self.buffer.move_left(true);
        self.moved(cx);
    }

    fn select_right(&mut self, _: &SelectRight, _: &mut Window, cx: &mut Context<Self>) {
        self.buffer.move_right(true);
        self.moved(cx);
    }

    fn word_left(&mut self, _: &WordLeft, _: &mut Window, cx: &mut Context<Self>) {
        self.buffer.move_word_left(false);
        self.moved(cx);
    }

    fn word_right(&mut self, _: &WordRight, _: &mut Window, cx: &mut Context<Self>) {
        self.buffer.move_word_right(false);
        self.moved(cx);
    }

    fn select_word_left(&mut self, _: &SelectWordLeft, _: &mut Window, cx: &mut Context<Self>) {
        self.buffer.move_word_left(true);
        self.moved(cx);
    }

    fn select_word_right(&mut self, _: &SelectWordRight, _: &mut Window, cx: &mut Context<Self>) {
        self.buffer.move_word_right(true);
        self.moved(cx);
    }

    // In a single-line field, Up and Down jump to the start and end.
    fn up(&mut self, _: &Up, _: &mut Window, cx: &mut Context<Self>) {
        if self.multiline {
            self.buffer.move_up(false);
        } else {
            self.buffer.move_to(0, false);
            cx.emit(TextFieldEvent::Previous);
        }
        self.moved(cx);
    }

    fn down(&mut self, _: &Down, _: &mut Window, cx: &mut Context<Self>) {
        if self.multiline {
            self.buffer.move_down(false);
        } else {
            self.buffer.move_to(self.buffer.len(), false);
            cx.emit(TextFieldEvent::Next);
        }
        self.moved(cx);
    }

    fn select_up(&mut self, _: &SelectUp, _: &mut Window, cx: &mut Context<Self>) {
        if self.multiline {
            self.buffer.move_up(true);
        } else {
            self.buffer.move_to(0, true);
        }
        self.moved(cx);
    }

    fn select_down(&mut self, _: &SelectDown, _: &mut Window, cx: &mut Context<Self>) {
        if self.multiline {
            self.buffer.move_down(true);
        } else {
            self.buffer.move_to(self.buffer.len(), true);
        }
        self.moved(cx);
    }

    fn home(&mut self, _: &Home, _: &mut Window, cx: &mut Context<Self>) {
        self.buffer.move_line_start(false);
        self.moved(cx);
    }

    fn end(&mut self, _: &End, _: &mut Window, cx: &mut Context<Self>) {
        self.buffer.move_line_end(false);
        self.moved(cx);
    }

    fn select_home(&mut self, _: &SelectHome, _: &mut Window, cx: &mut Context<Self>) {
        self.buffer.move_line_start(true);
        self.moved(cx);
    }

    fn select_end(&mut self, _: &SelectEnd, _: &mut Window, cx: &mut Context<Self>) {
        self.buffer.move_line_end(true);
        self.moved(cx);
    }

    fn select_all(&mut self, _: &SelectAll, _: &mut Window, cx: &mut Context<Self>) {
        self.buffer.select_all();
        self.moved(cx);
    }

    fn copy(&mut self, _: &Copy, _: &mut Window, cx: &mut Context<Self>) {
        // A masked field never puts its secret on the clipboard.
        if self.buffer.has_selection() && !self.style.masked {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.buffer.selected_text().to_owned(),
            ));
        }
    }

    fn cut(&mut self, _: &Cut, _: &mut Window, cx: &mut Context<Self>) {
        if self.buffer.has_selection() {
            if !self.style.masked {
                cx.write_to_clipboard(ClipboardItem::new_string(
                    self.buffer.selected_text().to_owned(),
                ));
            }
            let changed = self.buffer.backspace();
            self.edited(changed, cx);
        }
    }

    fn paste(&mut self, _: &Paste, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            let changed = self.buffer.insert(&text, self.multiline);
            self.edited(changed, cx);
        }
    }

    // Mouse.

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle);
        self.is_selecting = true;

        let offset = self.offset_for_position(event.position);
        match event.click_count {
            1 => self.buffer.move_to(offset, event.modifiers.shift),
            2 => self.buffer.select_word(offset),
            _ => self.buffer.select_line(offset),
        }
        self.moved(cx);
    }

    fn on_mouse_move(&mut self, event: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.is_selecting {
            let offset = self.offset_for_position(event.position);
            self.buffer.move_to(offset, true);
            self.moved(cx);
        }
    }

    fn on_mouse_up(&mut self, _: &MouseUpEvent, _: &mut Window, _: &mut Context<Self>) {
        self.is_selecting = false;
    }

    #[cfg(debug_assertions)]
    pub fn audit_scroll(
        &mut self,
        event: &ScrollWheelEvent,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.on_scroll(event, w, cx);
    }

    fn on_scroll(&mut self, event: &ScrollWheelEvent, _: &mut Window, cx: &mut Context<Self>) {
        let delta = event.delta.pixel_delta(if self.style.mono {
            theme::editor_line_height()
        } else {
            theme::ui_size(self.style.line_height.to_f64() as f32)
        });
        if !acw::domain::layout::field_accepts_wheel(
            self.multiline,
            delta.x.to_f64(),
            delta.y.to_f64(),
        ) {
            return;
        }
        let max = self
            .layout
            .as_ref()
            .map(|l| l.max_scroll)
            .unwrap_or_default();
        let next = point(
            (self.scroll.x - delta.x).clamp(px(0.), max.width),
            if self.multiline {
                (self.scroll.y - delta.y).clamp(px(0.), max.height)
            } else {
                px(0.)
            },
        );
        if next != self.scroll {
            self.scroll = next;
            // A field consumes only an axis it actually scrolls. At an edge,
            // leave the event available to its enclosing panel.
            cx.stop_propagation();
            cx.notify();
        }
    }

    /// Byte offset in the text nearest to a window position.
    fn offset_for_position(&self, position: Point<Pixels>) -> usize {
        match &self.layout {
            Some(layout) if !self.buffer.is_empty() => {
                layout.offset_at(position, self.buffer.len())
            }
            _ => 0,
        }
    }
}

impl Render for TextField {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.blur_subscription.is_none() {
            self.blur_subscription = Some(cx.on_blur(&self.focus_handle, window, |_, _, cx| {
                cx.emit(TextFieldEvent::Blurred)
            }));
        }
        if self.font_revision != theme::font_revision() {
            self.font_revision = theme::font_revision();
            self.layout = None;
            self.reveal_cursor = true;
        }
        div()
            .key_context("TextField")
            .track_focus(&self.focus_handle)
            .cursor(CursorStyle::IBeam)
            .on_action(cx.listener(Self::backspace))
            .on_action(cx.listener(Self::delete))
            .on_action(cx.listener(Self::enter))
            .on_action(cx.listener(Self::left))
            .on_action(cx.listener(Self::right))
            .on_action(cx.listener(Self::select_left))
            .on_action(cx.listener(Self::select_right))
            .on_action(cx.listener(Self::word_left))
            .on_action(cx.listener(Self::word_right))
            .on_action(cx.listener(Self::select_word_left))
            .on_action(cx.listener(Self::select_word_right))
            .on_action(cx.listener(Self::up))
            .on_action(cx.listener(Self::down))
            .on_action(cx.listener(Self::select_up))
            .on_action(cx.listener(Self::select_down))
            .on_action(cx.listener(Self::home))
            .on_action(cx.listener(Self::end))
            .on_action(cx.listener(Self::select_home))
            .on_action(cx.listener(Self::select_end))
            .on_action(cx.listener(Self::select_all))
            .on_action(cx.listener(Self::copy))
            .on_action(cx.listener(Self::cut))
            .on_action(cx.listener(Self::paste))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .on_scroll_wheel(cx.listener(Self::on_scroll))
            .w_full()
            .when(self.multiline, |field| field.h_full())
            .when(!self.multiline, |field| {
                field.h_full().flex().items_center()
            })
            .text_size(if self.style.mono {
                theme::editor_size()
            } else {
                theme::ui_size(self.style.font_size.to_f64() as f32)
            })
            .line_height(if self.style.mono {
                theme::editor_line_height()
            } else {
                theme::ui_size(self.style.line_height.to_f64() as f32)
            })
            .when(self.style.mono, |field| {
                field.font_family(theme::font_mono())
            })
            .child(TextElement { field: cx.entity() })
    }
}
