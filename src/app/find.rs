//! Moving around the response body and finding text in it, by mouse or by
//! Vim-style keys. The pure search lives in `acw::format`.

use acw::format::{LineMatch, step_match};
use std::{
    collections::HashSet,
    sync::{Arc, atomic::AtomicBool},
};
#[derive(Default)]
pub(super) struct BodySearch {
    generation: u64,
    pub matches: Arc<Vec<LineMatch>>,
    pub lines: Arc<HashSet<usize>>,
    pub pending: bool,
    pub truncated: bool,
    work: Option<super::worker::CancellableWork>,
}
use gpui::{App, AppContext, Context, ScrollStrategy, Window};

use super::AcwApp;
use super::MainView;
use super::request::ResponseTab;

/// Lines moved by the half-page keys.
const HALF_PAGE: isize = 12;

impl AcwApp {
    /// Lines the response body list shows, including the "more bytes" note.
    fn body_line_count(&self) -> usize {
        self.active_draft().shown_body.as_ref().map_or(0, |body| {
            body.row_count() + usize::from(body.hidden_bytes > 0)
        })
    }

    /// Every match of the find box in the shown body. Empty when find is closed.
    pub(super) fn find_matches(&self, _cx: &App) -> Arc<Vec<LineMatch>> {
        self.body_search.matches.clone()
    }

    pub(super) fn open_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.projects.active.is_none()
            || self.open_tabs.is_empty()
            || self.projects.overview
            || self.active_draft().shown_body.is_none()
        {
            self.show_toast("Open a response before searching its body.", cx);
            return;
        }
        if self.view_preferences.response_collapsed {
            self.view_preferences.response_collapsed = false;
            self.mark_dirty(cx);
        }
        self.view = MainView::Requests;
        let id = self.active;
        self.set_response_tab(id, ResponseTab::Body, cx);
        self.find_open = true;
        self.find_field.read(cx).focus(window);
        cx.notify();
    }

    pub(super) fn close_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.find_open = false;
        self.find_restart(cx);
        window.focus(&self.focus_handle);
        cx.notify();
    }

    /// The query changed: start again from the first match.
    pub(super) fn find_restart(&mut self, cx: &mut Context<Self>) {
        let generation = self.body_search.generation.wrapping_add(1);
        self.body_search = BodySearch {
            generation,
            ..Default::default()
        };
        self.find_current = 0;
        if !self.find_open {
            return;
        }
        let query = self.find_field.read(cx).text().to_owned();
        let Some(body) = self
            .active_draft()
            .shown_body
            .clone()
            .filter(|_| !query.is_empty())
        else {
            cx.notify();
            return;
        };
        self.body_search.pending = true;
        let cancel = Arc::new(AtomicBool::new(false));
        let guard = cancel.clone();
        let task = cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(120))
                .await;
            let result = cx
                .background_spawn(async move {
                    body.search(&query, &guard).map(|result| {
                        let lines = Arc::new(result.matches.iter().map(|m| m.line).collect());
                        (Arc::new(result.matches), lines, result.truncated)
                    })
                })
                .await;
            this.update(cx, |this, cx| {
                if this.body_search.generation != generation {
                    return;
                }
                if let Some((matches, lines, truncated)) = result {
                    this.body_search.matches = matches;
                    this.body_search.lines = lines;
                    this.body_search.truncated = truncated;
                    if let Some(first) = this.body_search.matches.first() {
                        this.cursor_to(first.line, cx);
                    }
                }
                this.body_search.pending = false;
                this.body_search.work = None;
                cx.notify();
            })
            .ok();
        });
        self.body_search.work = Some(super::worker::CancellableWork {
            cancel,
            _task: task,
        });
        cx.notify();
    }

    pub(super) fn step_find(&mut self, forward: bool, cx: &mut Context<Self>) {
        let matches = self.find_matches(cx);
        let current = (self.find_current < matches.len()).then_some(self.find_current);
        // Stepping from "no current match" starts at the first or the last.
        let Some(next) = step_match(current, matches.len(), forward) else {
            return;
        };
        self.find_current = next;
        self.cursor_to(matches[next].line, cx);
    }

    /// Puts the cursor line on `line` and scrolls it into view.
    pub(super) fn cursor_to(&mut self, line: usize, cx: &mut Context<Self>) {
        let last = self.body_line_count().saturating_sub(1);
        self.body_cursor = line.min(last);
        let local = self.body_navigation.rows.locate(self.body_cursor);
        self.body_scroll
            .scroll_to_item(local, ScrollStrategy::Center);
        cx.notify();
    }

    pub(super) fn move_cursor(&mut self, delta: isize, cx: &mut Context<Self>) {
        let target = self.body_cursor.saturating_add_signed(delta);
        self.cursor_to(target, cx);
    }

    pub(super) fn move_half_page(&mut self, down: bool, cx: &mut Context<Self>) {
        self.move_cursor(if down { HALF_PAGE } else { -HALF_PAGE }, cx);
    }

    pub(super) fn cursor_to_end(&mut self, cx: &mut Context<Self>) {
        let last = self.body_line_count().saturating_sub(1);
        self.cursor_to(last, cx);
    }

    /// Moves to the next or previous response tab, wrapping around.
    pub(super) fn cycle_response_tab(&mut self, forward: bool, cx: &mut Context<Self>) {
        let id = self.active;
        let current = ResponseTab::ALL
            .iter()
            .position(|tab| *tab == self.active_draft().response_tab)
            .unwrap_or(0);
        let count = ResponseTab::ALL.len();
        let next = if forward {
            (current + 1) % count
        } else {
            (current + count - 1) % count
        };
        self.set_response_tab(id, ResponseTab::ALL[next], cx);
    }

    pub(super) fn toggle_vim(&mut self, cx: &mut Context<Self>) {
        self.vim = !self.vim;
        let message = if self.vim {
            "Vim navigation on: j k, gg G, / n N, h l, i"
        } else {
            "Vim navigation off"
        };
        self.mark_dirty(cx);
        self.show_toast(message, cx);
    }
}
