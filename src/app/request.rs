//! State of one editable request: its fields, tab selections, and what it last showed.

use std::sync::Arc;
use std::time::Instant;

use acw::domain::{
    ApiKeyPlacement, Auth, AuthKind, Environment, KeyValueRow, Method, RequestSpec,
    RequestTemplate, enabled_headers, parse_timeout, request_path,
};
use acw::format::BodyPresentation;
use gpui::{App, Entity, Task};

use crate::ui::components::text_field::TextField;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RequestTab {
    Params,
    Headers,
    Auth,
    Body,
    Curl,
    Settings,
}

impl RequestTab {
    pub const ALL: [RequestTab; 6] = [
        Self::Params,
        Self::Headers,
        Self::Auth,
        Self::Body,
        Self::Curl,
        Self::Settings,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Params => "Params",
            Self::Headers => "Headers",
            Self::Auth => "Auth",
            Self::Body => "Body",
            Self::Curl => "cURL",
            Self::Settings => "Settings",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResponseTab {
    Body,
    Headers,
    Timeline,
    Redirects,
    Tls,
    Connection,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BodyViewMode {
    Pretty,
    Raw,
}

impl ResponseTab {
    pub const ALL: [ResponseTab; 6] = [
        Self::Body,
        Self::Headers,
        Self::Timeline,
        Self::Tls,
        Self::Connection,
        Self::Redirects,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Body => "Body",
            Self::Headers => "Headers",
            Self::Timeline => "Timeline",
            Self::Redirects => "Flow",
            Self::Tls => "TLS",
            Self::Connection => "Connection",
        }
    }
}

/// Which table a row belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowKind {
    Param,
    Header,
}

impl RowKind {
    pub fn add_label(self) -> &'static str {
        match self {
            Self::Param => "Add param…",
            Self::Header => "Add header…",
        }
    }
}

/// One editable row of a params or headers table.
pub struct RowState {
    pub focus: gpui::FocusHandle,
    pub id: u64,
    pub enabled: bool,
    pub key: Entity<TextField>,
    pub value: Entity<TextField>,
}

impl RowState {
    pub fn to_row(&self, cx: &App) -> KeyValueRow {
        KeyValueRow {
            enabled: self.enabled,
            key: self.key.read(cx).text().to_owned(),
            value: self.value.read(cx).text().to_owned(),
        }
    }
}

/// A request that has been sent and has not answered yet. Dropping it cancels
/// the request.
pub struct InFlight {
    pub upload_progress: Option<acw::backend::UploadProgress>,
    pub started: Instant,
    pub redirect_parent: Option<u64>,
    pub _task: Task<()>,
}

/// The Auth tab: which kind is chosen and the text typed for each kind. Fields for
/// the kinds not chosen keep their text, so switching back loses nothing.
#[derive(Clone)]
pub struct AuthDraft {
    pub inherit: bool,
    pub kind: AuthKind,
    pub username: Entity<TextField>,
    pub password: Entity<TextField>,
    pub token: Entity<TextField>,
    pub key_name: Entity<TextField>,
    pub key_value: Entity<TextField>,
    pub placement: ApiKeyPlacement,
    /// Secret fields show their text instead of bullets.
    pub reveal: bool,
}

impl AuthDraft {
    pub fn secret_fields(&self) -> [&Entity<TextField>; 3] {
        [&self.password, &self.token, &self.key_value]
    }

    pub fn to_auth(&self, cx: &App) -> Auth {
        let text = |field: &Entity<TextField>| field.read(cx).text().to_owned();
        match self.kind {
            AuthKind::None => Auth::None,
            AuthKind::Basic => Auth::Basic {
                username: text(&self.username),
                password: text(&self.password),
            },
            AuthKind::Bearer => Auth::Bearer {
                token: text(&self.token),
            },
            AuthKind::ApiKey => Auth::ApiKey {
                name: text(&self.key_name),
                value: text(&self.key_value),
                placement: self.placement,
            },
        }
    }
}

pub struct RequestDraft {
    pub stable_id: String,
    pub name: String,
    pub folder: Option<String>,
    pub id: u64,
    pub method: Method,
    pub url: Entity<TextField>,
    pub params: Vec<RowState>,
    pub headers: Vec<RowState>,
    pub body: Entity<TextField>,
    pub body_editor: super::body_editor::BodyEditor,
    pub auth: AuthDraft,
    /// Timeout in seconds, as typed on the Settings tab.
    pub timeout: Entity<TextField>,
    /// Maximum received and decoded response body size, in MiB.
    pub response_limit: Entity<TextField>,
    pub request_tab: RequestTab,
    pub response_tab: ResponseTab,
    pub body_view: BodyViewMode,
    pub shown_body_view: BodyViewMode,
    /// History number of the run being shown.
    pub shown_run: Option<u64>,
    pub flow_anchor: Option<u64>,
    /// The shown run's body, prepared once for display.
    pub shown_body: Option<Arc<BodyPresentation>>,
    /// The body being prepared off the UI thread; the displayed run swaps atomically.
    pub pending_run: Option<u64>,
    pub presentation_task: Option<super::worker::CancellableWork>,
    pub in_flight: Option<InFlight>,
    /// Why the last send did not start, such as an invalid URL.
    pub error: Option<String>,
    /// Check the server certificate (on by default).
    pub verify_tls: bool,
    /// Follow redirects automatically instead of stopping at the 3xx response.
    pub follow_redirects: bool,
}

impl RequestDraft {
    pub fn label(&self, cx: &App) -> String {
        if self.name.is_empty() {
            self.path(cx)
        } else {
            self.name.clone()
        }
    }

    pub fn path(&self, cx: &App) -> String {
        request_path(self.url.read(cx).text())
    }

    pub fn rows(&self, kind: RowKind) -> &Vec<RowState> {
        match kind {
            RowKind::Param => &self.params,
            RowKind::Header => &self.headers,
        }
    }

    pub fn rows_mut(&mut self, kind: RowKind) -> &mut Vec<RowState> {
        match kind {
            RowKind::Param => &mut self.params,
            RowKind::Header => &mut self.headers,
        }
    }

    pub fn key_values(&self, kind: RowKind, cx: &App) -> Vec<KeyValueRow> {
        self.rows(kind).iter().map(|row| row.to_row(cx)).collect()
    }

    /// Number of rows that will take effect, shown as the tab badge.
    pub fn active_count(&self, kind: RowKind, cx: &App) -> usize {
        self.key_values(kind, cx)
            .iter()
            .filter(|row| row.enabled && !row.key.trim().is_empty())
            .count()
    }

    /// The request as it would be sent now, or why it cannot be sent.
    pub fn build_spec(
        &self,
        cx: &App,
        environment: Option<&Environment>,
        auth: Auth,
    ) -> Result<RequestSpec, String> {
        let body = self.body.read(cx).text();
        let mut spec = RequestTemplate {
            method: self.method,
            url: self.url.read(cx).text(),
            headers: enabled_headers(&self.key_values(RowKind::Header, cx)),
            body: None,
            auth,
            verify_tls: self.verify_tls,
            timeout: parse_timeout(self.timeout.read(cx).text())?,
            response_body_limit: acw::domain::parse_response_limit(
                self.response_limit.read(cx).text(),
            )?,
        }
        .resolve(environment)?;
        if self.method.allows_body() {
            use acw::domain::body::{BodyMode, PartKind};
            if (self.body_editor.settings.mode == BodyMode::Binary && self.body_editor.file_pending)
                || (self.body_editor.settings.mode == BodyMode::Multipart
                    && self
                        .body_editor
                        .multipart
                        .iter()
                        .any(|r| r.row.enabled && r.kind == PartKind::File && r.pending))
            {
                return Err("Wait for the selected file to finish checking before sending.".into());
            }
            let settings = self.body_editor.snapshot(cx, false);
            let built = settings.build_with_boundary(
                if settings.mode.is_text() { body } else { "" },
                &acw::domain::Resolver::new(environment)?,
                &self.body_editor.boundary,
            )?;
            built.apply_headers(&mut spec.headers)?;
            spec.body = built.inline;
            spec.upload = built.upload;
        }
        Ok(spec)
    }
}
