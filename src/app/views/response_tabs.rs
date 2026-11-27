use crate::{
    app::{
        AcwApp,
        request::{RequestDraft, ResponseTab},
    },
    ui::{
        components::{secondary_button, tab},
        icons::{Icon, icon},
        theme::{self, rgb},
    },
};
use acw::domain::{HistoryEntry, ResponseSnapshot};
use gpui::{Context, Div, Stateful, div, prelude::*, px};
impl AcwApp {
    pub(super) fn render_response_tabs(
        &self,
        draft: &RequestDraft,
        _entry: &HistoryEntry,
        response: Option<&ResponseSnapshot>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let selected = if response.is_none() && draft.response_tab != ResponseTab::Redirects {
            ResponseTab::Body
        } else {
            draft.response_tab
        };
        let mut tabs = div()
            .id("response-editor-tabs")
            .map(|s| crate::ui::scroll_audit::observe(s, "response-editor-tabs"))
            .overflow_x_scroll()
            .flex()
            .flex_none()
            .items_center()
            .gap_3()
            .px_4()
            .border_b_1()
            .border_color(rgb(theme::BORDER));
        for kind in ResponseTab::ALL {
            if response.is_none() && !matches!(kind, ResponseTab::Body | ResponseTab::Redirects) {
                continue;
            }
            let id = draft.id;
            let badge = match kind {
                ResponseTab::Headers => response.map(|r| r.headers.len()),
                _ => None,
            };
            tabs = tabs.child(
                tab(
                    ("response-tab", kind as usize),
                    if response.is_none() && kind == ResponseTab::Body {
                        "Error"
                    } else {
                        kind.label()
                    },
                    kind == selected,
                    badge,
                )
                .on_click(cx.listener(move |this, _, _, cx| this.set_response_tab(id, kind, cx))),
            );
        }
        tabs
    }
    /// Keep protocol and route count together when a narrow header wraps.
    pub(super) fn render_response_protocol(
        &self,
        draft: &RequestDraft,
        entry: &HistoryEntry,
        response: &ResponseSnapshot,
        cx: &mut Context<Self>,
    ) -> Div {
        let count = self
            .history
            .flow(self.redirect_flow_number(draft, entry.number))
            .map_or(0, |f| f.followed());
        let id = draft.id;
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap_2()
            .child(super::response_pane::meta(
                Icon::Network,
                response.http_version.clone(),
            ))
            .when(count > 0, |row| {
                row.child(
                    secondary_button(
                        "response-flow-count",
                        format!("{count} redirect{}", if count == 1 { "" } else { "s" }),
                    )
                    .border_0()
                    .child(icon(Icon::ChevronRight, px(12.), theme::TEXT_DIM))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.set_response_tab(id, ResponseTab::Redirects, cx)
                    })),
                )
            })
    }
}
