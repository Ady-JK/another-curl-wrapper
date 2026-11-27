//! Immutable, masked Capture rows prepared once per selection/reveal revision.
use super::capture::CaptureTab;
use crate::ui::theme;
use acw::{
    capture::{CapturedExchange, display_value},
    domain::reason_phrase,
    format::{BodyKind, format_duration, present},
};
use gpui::SharedString;
use std::{cell::RefCell, sync::Arc};
#[derive(Clone)]
pub(super) enum MessageRow {
    Header(SharedString, SharedString),
    Text(SharedString, u32, bool),
}
#[derive(Default)]
pub(super) struct CapturePreview(
    RefCell<Option<(u64, CaptureTab, bool, u64, Arc<Vec<MessageRow>>)>>,
);
impl CapturePreview {
    pub fn clear(&self) {
        self.0.borrow_mut().take();
    }
    pub fn rows(
        &self,
        exchange: &CapturedExchange,
        tab: CaptureTab,
        reveal: bool,
        revision: u64,
    ) -> Arc<Vec<MessageRow>> {
        let mut cached = self.0.borrow_mut();
        if let Some((id, t, r, v, rows)) = &*cached {
            if *id == exchange.id && *t == tab && *r == reveal && *v == revision {
                return rows.clone();
            }
        }
        let mut rows = Vec::new();
        let (headers, body, truncated) = if tab == CaptureTab::Request {
            (
                &exchange.request_headers,
                &exchange.request_body,
                exchange.request_body_truncated,
            )
        } else {
            if let Some(code) = exchange.status {
                rows.push(MessageRow::Text(
                    format!(
                        "{code} {} · {}",
                        reason_phrase(code),
                        format_duration(exchange.duration)
                    )
                    .into(),
                    theme::status_color(code),
                    false,
                ));
            } else if let Some(error) = &exchange.error {
                rows.push(MessageRow::Text(error.clone().into(), theme::BAD, false));
            }
            (
                &exchange.response_headers,
                &exchange.response_body,
                exchange.response_body_truncated,
            )
        };
        for header in headers {
            rows.push(MessageRow::Header(
                format!("{}:", header.name).into(),
                display_value(&header.name, &header.value, reveal).into(),
            ));
        }
        rows.push(MessageRow::Text("BODY".into(), theme::TEXT_DIM, true));
        let shown = present(body);
        if shown.kind == BodyKind::Empty {
            rows.push(MessageRow::Text("No body".into(), theme::TEXT_MUTED, false));
        } else {
            for line in shown.lines.iter().take(200) {
                rows.push(MessageRow::Text(line.clone().into(), theme::TEXT, false));
            }
            if shown.lines.len() > 200 {
                rows.push(MessageRow::Text(
                    format!("… {} more lines not shown", shown.lines.len() - 200).into(),
                    theme::TEXT_DIM,
                    false,
                ));
            }
        }
        if truncated {
            rows.push(MessageRow::Text(
                "The body was cut at 1 MiB.".into(),
                theme::TEXT_DIM,
                false,
            ));
        }
        let rows = Arc::new(rows);
        *cached = Some((exchange.id, tab, reveal, revision, rows.clone()));
        rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn capture_cache_masks_again_and_invalidates_reused_capture_ids() {
        let cache = CapturePreview::default();
        let mut entry = CapturedExchange {
            id: 1,
            method: "GET".into(),
            url: "http://127.0.0.1/fixture".into(),
            request_headers: vec![acw::domain::Header {
                name: "Authorization".into(),
                value: "fixture-secret".into(),
            }],
            request_body: vec![],
            request_body_truncated: false,
            status: Some(200),
            response_headers: vec![],
            response_body: vec![],
            response_body_truncated: false,
            duration: std::time::Duration::ZERO,
            error: None,
        };
        let header = |rows: &Vec<MessageRow>| match &rows[0] {
            MessageRow::Header(_, v) => v.to_string(),
            _ => panic!("expected header"),
        };
        let masked = cache.rows(&entry, CaptureTab::Request, false, 0);
        assert!(!header(&masked).contains("fixture-secret"));
        assert!(Arc::ptr_eq(
            &masked,
            &cache.rows(&entry, CaptureTab::Request, false, 0)
        ));
        assert_eq!(
            header(&cache.rows(&entry, CaptureTab::Request, true, 0)),
            "fixture-secret"
        );
        assert!(
            !header(&cache.rows(&entry, CaptureTab::Request, false, 0)).contains("fixture-secret")
        );
        entry.request_headers[0].value = "changed".into();
        assert_eq!(
            header(&cache.rows(&entry, CaptureTab::Request, true, 1)),
            "changed"
        );
        cache.clear();
        assert!(!Arc::ptr_eq(
            &masked,
            &cache.rows(&entry, CaptureTab::Request, false, 1)
        ));
    }
}
