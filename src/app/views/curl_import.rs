use crate::ui::theme::rgb;
use gpui::{Context, FontWeight, div, prelude::*, px};

use crate::app::AcwApp;
use crate::ui::{
    components::{primary_button, secondary_button},
    theme,
};

impl AcwApp {
    pub(in crate::app) fn render_curl_import_card(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let ready = self.curl_import.ready();
        let invalid = matches!(self.curl_import.preview, Some(Err(_)));
        let preview = self
            .curl_import
            .preview
            .as_ref()
            .and_then(|r| r.as_ref().ok());
        super::overlay::card(640., cx)
            .child(div().id("curl-import-content").map(|s|crate::ui::scroll_audit::observe(s,"curl-import-content")).flex().flex_col().min_h_0().overflow_y_scroll().gap_3().p_4()
                .child(div().text_base().font_weight(FontWeight::SEMIBOLD).child("Import cURL"))
                .child(div().text_sm().text_color(rgb(theme::TEXT_MUTED)).child("Create a new request to review before sending."))
                .child(div().h(px(180.)).flex_none().p_3().rounded_md().bg(rgb(theme::BG_INPUT)).border_1().border_color(rgb(theme::BORDER_STRONG)).child(self.curl_import.field.clone()))
                .children(preview.map(|imported| div().text_sm().font_family(theme::font_mono()).child(format!("{}  {}", imported.request.method, acw::persist::redact_url(imported.request.url.as_str())))))
                .child(div().text_xs().text_color(rgb(if invalid { theme::BAD } else { theme::TEXT_MUTED })).child(self.curl_preview_summary()))
                .child(div().text_xs().text_color(rgb(theme::TEXT_MUTED)).child("Commands are parsed as text. Nothing is executed or sent. Unsupported options are reported above."))
                .child(div().flex().justify_end().items_center().gap_2().pt_1()
                    .child(secondary_button("import-cancel", "Cancel").on_click(cx.listener(|this, _, window, cx| this.close_overlay(window, cx))))
                    .child(primary_button("import-confirm", "Import request", Some("⌘↵"))
                        .when(!ready, |button| button.opacity(0.4).cursor_default())
                        .when(ready, |button| button.on_click(cx.listener(|this, _, window, cx| this.apply_curl_import(window, cx)))))))
    }
}
