//! Development-only fixture drafts; never compiled into the release application.
use super::{AcwApp, request::RequestTab};
use acw::domain::Method;
use gpui::Context;
impl AcwApp {
    /// The starting requests: the Test lab endpoints, ready to send.
    pub(super) fn seed_examples(&mut self, cx: &mut Context<Self>) {
        let first = self.add_request(
            Method::Get,
            "http://127.0.0.1:8080/ok",
            &[("Accept", "application/json")],
            "",
            cx,
        );
        self.add_request(Method::Get, "http://127.0.0.1:8080/delay/500", &[], "", cx);
        self.add_request(Method::Get, "http://127.0.0.1:8080/nope", &[], "", cx);
        let echo = self.add_request(
            Method::Post,
            "http://127.0.0.1:8080/echo?source=acw",
            &[
                ("Content-Type", "application/json"),
                ("X-Request-ID", "acw-demo"),
            ],
            "{\n  \"product\": 42\n}",
            cx,
        );
        if let Some(draft) = self.draft_mut(echo) {
            draft.request_tab = RequestTab::Body;
        }
        // The test server's HTTPS port uses a self-signed certificate, so this
        // request skips verification to show the TLS and HTTP/2 details.
        let secure = self.add_request(
            Method::Get,
            "https://127.0.0.1:8443/ok",
            &[("Accept", "application/json")],
            "",
            cx,
        );
        if let Some(draft) = self.draft_mut(secure) {
            draft.verify_tls = false;
        }
        // A three-hop redirect chain: Follow it by hand, or turn on automatic following.
        self.add_request(Method::Get, "http://127.0.0.1:8080/redirect/3", &[], "", cx);
        self.open_request(first, cx);
    }
}
