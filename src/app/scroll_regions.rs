//! Wheel events dirty the GPUI view currently being rendered. Separate cached
//! views let GPUI reuse unrelated layout/paint work while scrolling. Explicit
//! AcwApp notifications still invalidate all regions through their subscriptions.
//! Keep listeners on the owner so actions, focus and model mutations stay shared.
use super::AcwApp;
use gpui::{
    AnyElement, AnyView, Context, Entity, IntoElement, Render, Subscription, WeakEntity, Window,
    div, prelude::*, px,
};

#[derive(Clone, Copy)]
pub(super) enum Kind {
    Sidebar,
    Request,
    Response,
    FlowDetails,
    FontList,
}

pub(super) struct ScrollRegions {
    sidebar: Entity<Region>,
    request: Entity<Region>,
    response: Entity<Region>,
    details: Entity<Region>,
    fonts: Entity<Region>,
}

struct Region {
    owner: WeakEntity<AcwApp>,
    kind: Kind,
    _changes: Subscription,
}

impl ScrollRegions {
    pub fn new(cx: &mut Context<AcwApp>) -> Self {
        let owner = cx.entity();
        let mut create = |kind| {
            cx.new(|cx| Region {
                owner: owner.downgrade(),
                kind,
                _changes: cx.observe(&owner, |_, _, cx| cx.notify()),
            })
        };
        Self {
            sidebar: create(Kind::Sidebar),
            request: create(Kind::Request),
            response: create(Kind::Response),
            details: create(Kind::FlowDetails),
            fonts: create(Kind::FontList),
        }
    }
    #[cfg(target_os = "macos")]
    pub(super) fn notify_fonts(&self, cx: &mut gpui::App) {
        self.fonts.update(cx, |_, cx| cx.notify());
    }
    fn view(&self, kind: Kind) -> AnyView {
        match kind {
            Kind::Sidebar => self.sidebar.clone().into(),
            Kind::Request => self.request.clone().into(),
            Kind::Response => self.response.clone().into(),
            Kind::FlowDetails => self.details.clone().into(),
            Kind::FontList => self.fonts.clone().into(),
        }
    }
}

impl Render for Region {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(debug_assertions)]
        super::debug_scroll_trace::region_render(match self.kind {
            Kind::Sidebar => "sidebar",
            Kind::Request => "request",
            Kind::Response => "response",
            Kind::FlowDetails => "flow-details",
            Kind::FontList => "font-list",
        });
        let kind = self.kind;
        let content = self
            .owner
            .update(cx, |app, cx| app.render_scroll_region(kind, window, cx))
            .unwrap_or_else(|_| div().into_any_element());
        div()
            .key_context("ScrollRegion")
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .min_w_0()
            .child(content)
    }
}

impl AcwApp {
    pub(super) fn scroll_region(&self, kind: Kind, window: &Window) -> AnyView {
        let mut layout = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .size_full();
        if matches!(kind, Kind::Sidebar) {
            layout = div().flex().flex_col().flex_none().min_h_0().h_full().w(px(
                self.sidebar_extent(window.viewport_size().width.to_f64() as f32)
            ));
        }
        if matches!(kind, Kind::FontList) {
            layout = div().w_full().h(px(310.)).flex_none().min_w_0();
        }
        self.scroll_regions
            .as_ref()
            .expect("initialized scroll views")
            .view(kind)
            .cached(layout.style().clone())
    }
    fn render_scroll_region(
        &self,
        kind: Kind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match kind {
            Kind::Sidebar => self.render_sidebar(window, cx).into_any_element(),
            Kind::Request => self.render_request_pane(window, cx).into_any_element(),
            Kind::Response => self.render_response_pane(window, cx).into_any_element(),
            Kind::FontList => self.render_font_list(cx).into_any_element(),
            Kind::FlowDetails => {
                match self
                    .flow_view
                    .selected
                    .and_then(|n| self.flow_view.rows.iter().find(|r| r.step.number == n))
                {
                    Some(row) => self
                        .render_flow_details(row, self.flow_view.anchor.unwrap(), cx)
                        .into_any_element(),
                    None => div().into_any_element(),
                }
            }
        }
    }
}
