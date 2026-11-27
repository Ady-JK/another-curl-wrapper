//! The proxy used for requests to external hosts: the environment's, or one set
//! here. It lives for the session only, because it may carry credentials.

use acw::backend::{ProxyConfig, ProxyEndpoint};
use gpui::{Context, Window};

use super::AcwApp;

impl AcwApp {
    /// Applies the proxy typed in Settings. An empty box goes back to the environment's.
    pub(super) fn apply_proxy(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.proxy_field.read(cx).text().trim().to_owned();

        if text.is_empty() {
            self.proxy_override = None;
            self.backend.set_proxy(self.env_proxy.clone());
        } else {
            match ProxyEndpoint::parse(&text) {
                Ok(endpoint) => {
                    let config = ProxyConfig {
                        no_proxy: self.env_proxy.no_proxy.clone(),
                        ..ProxyConfig::all(endpoint.clone())
                    };
                    self.backend.set_proxy(config);
                    self.proxy_override = Some(endpoint);
                }
                Err(message) => {
                    self.proxy_error = Some(message);
                    cx.notify();
                    return;
                }
            }
        }

        self.proxy_text = text;
        self.proxy_error = None;
        self.close_overlay(window, cx);
        self.show_toast(self.proxy_summary(), cx);
    }

    /// One sentence saying where requests to external hosts go.
    pub(super) fn proxy_summary(&self) -> String {
        if let Some(endpoint) = &self.proxy_override {
            return format!("Using proxy {} (set here, not saved).", endpoint.address());
        }
        let from_environment = self
            .env_proxy
            .https
            .as_ref()
            .or(self.env_proxy.http.as_ref());
        match from_environment {
            Some(endpoint) => format!(
                "Using the proxy from the environment: {}.",
                endpoint.address()
            ),
            None => "Direct connection, no proxy.".to_owned(),
        }
    }
}
