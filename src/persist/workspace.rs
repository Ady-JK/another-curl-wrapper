//! What is saved between sessions: requests, which tabs are open, and layout.
//! Secrets are not part of this format and are stripped by `redacted()`.

use crate::domain::Environment;
use serde::{Deserialize, Serialize};

use super::redact::{is_secret_name, redact_body, redact_header_value, redact_url};

pub const FORMAT_VERSION: u32 = 8;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedWorkspace {
    #[serde(default)]
    pub shared_auth: super::SavedScopedAuth,
    #[serde(default)]
    pub view_preferences: crate::domain::layout::ViewPreferences,
    #[serde(default)]
    pub folders: Vec<crate::domain::organization::Folder>,
    pub version: u32,
    pub requests: Vec<SavedRequest>,
    /// Indexes into `requests`, in tab order.
    pub open_tabs: Vec<usize>,
    pub active: usize,
    pub request_height: f32,
    pub show_compare: bool,
    /// Vim-style keyboard navigation of the response.
    #[serde(default)]
    pub vim: bool,
    #[serde(default)]
    pub environments: Vec<Environment>,
    #[serde(default)]
    pub active_environment: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedRequest {
    /// Missing in older workspaces: preserve their explicit auth choice.
    #[serde(default)]
    pub auth_inherit: bool,
    #[serde(default)]
    pub stable_id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub folder: Option<String>,
    pub method: String,
    pub url: String,
    pub headers: Vec<SavedRow>,
    pub body: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body_settings: Option<crate::domain::body::BodySettings>,
    #[serde(default = "enabled")]
    pub verify_tls: bool,
    #[serde(default)]
    pub follow_redirects: bool,
    /// Seconds, as typed.
    #[serde(default = "default_timeout")]
    pub timeout: String,
    #[serde(default = "default_response_limit")]
    pub response_limit_mib: String,
    #[serde(default)]
    pub auth: SavedAuth,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedRow {
    pub enabled: bool,
    pub key: String,
    pub value: String,
}

/// The shape of a request's authentication, without its secrets: the password,
/// token, and API key value are never saved.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedAuth {
    /// `none`, `basic`, `bearer`, or `apikey`.
    pub kind: String,
    pub username: String,
    pub key_name: String,
    /// `header` or `query`.
    pub key_placement: String,
    /// Variable names only. These fields can never hold literal credentials.
    #[serde(default)]
    pub password_variable: Option<String>,
    #[serde(default)]
    pub token_variable: Option<String>,
    #[serde(default)]
    pub key_value_variable: Option<String>,
}

impl Default for SavedAuth {
    fn default() -> Self {
        Self {
            kind: "none".to_owned(),
            username: String::new(),
            key_name: String::new(),
            key_placement: "header".to_owned(),
            password_variable: None,
            token_variable: None,
            key_value_variable: None,
        }
    }
}

fn enabled() -> bool {
    true
}

fn default_timeout() -> String {
    "30".to_owned()
}

fn default_response_limit() -> String {
    "256".into()
}

impl SavedRequest {
    fn redacted(&self) -> Self {
        Self {
            auth_inherit: self.auth_inherit,
            stable_id: self.stable_id.clone(),
            name: self.name.clone(),
            folder: self.folder.clone(),
            method: self.method.clone(),
            url: redact_url(&self.url),
            headers: self
                .headers
                .iter()
                .map(|row| SavedRow {
                    enabled: row.enabled,
                    key: row.key.clone(),
                    value: redact_header_value(&row.key, &row.value),
                })
                .collect(),
            body: super::body::redact_typed_body(
                &self.body,
                self.body_settings.as_ref().map(|b| {
                    if b.mode.is_text() {
                        b.mode
                    } else {
                        b.text_mode
                    }
                }),
            ),
            body_settings: self
                .body_settings
                .as_ref()
                .map(super::body::redact_settings),
            verify_tls: self.verify_tls,
            follow_redirects: self.follow_redirects,
            timeout: self.timeout.clone(),
            response_limit_mib: self.response_limit_mib.clone(),
            auth: SavedAuth {
                password_variable: self
                    .auth
                    .password_variable
                    .clone()
                    .filter(|n| crate::domain::valid_variable_name(n)),
                token_variable: self
                    .auth
                    .token_variable
                    .clone()
                    .filter(|n| crate::domain::valid_variable_name(n)),
                key_value_variable: self
                    .auth
                    .key_value_variable
                    .clone()
                    .filter(|n| crate::domain::valid_variable_name(n)),
                ..self.auth.clone()
            },
        }
    }
}

impl SavedWorkspace {
    /// A copy that is safe to write to disk.
    pub fn redacted(&self) -> Self {
        Self {
            version: FORMAT_VERSION,
            shared_auth: self.shared_auth.redacted(),
            requests: self.requests.iter().map(SavedRequest::redacted).collect(),
            environments: self
                .environments
                .iter()
                .cloned()
                .map(|mut environment| {
                    for variable in &mut environment.variables {
                        variable.secret |= is_secret_name(&variable.name);
                        variable.value = if variable.secret {
                            String::new()
                        } else if variable.value.starts_with("http://")
                            || variable.value.starts_with("https://")
                        {
                            redact_url(&variable.value)
                        } else {
                            redact_body(&variable.value)
                        };
                    }
                    environment
                })
                .collect(),
            ..self.clone()
        }
    }

    /// Repairs what a hand-edited or older file might get wrong, so loading never
    /// leaves the app without a valid active tab. Returns `None` when there is
    /// nothing to restore.
    pub fn sanitized(mut self) -> Option<Self> {
        if self.requests.is_empty() && self.version < 6 {
            return None;
        }
        use crate::domain::organization::{new_id, valid_id, validate_folders, validate_name};
        let mut ids = std::collections::HashSet::new();
        for folder in &mut self.folders {
            if !valid_id(&folder.id) || !ids.insert(folder.id.clone()) {
                folder.id = new_id();
                ids.insert(folder.id.clone());
            }
            if validate_name(&folder.name).is_err() {
                folder.name = "Folder".into();
            }
        }
        if validate_folders(&self.folders).is_err() {
            for request in &mut self.requests {
                if request.auth_inherit {
                    request.auth_inherit = false;
                    request.auth = SavedAuth::default();
                }
            }
            for folder in &mut self.folders {
                folder.parent = None;
            }
        }
        for request in &mut self.requests {
            if !valid_id(&request.stable_id) || !ids.insert(request.stable_id.clone()) {
                request.stable_id = new_id();
                ids.insert(request.stable_id.clone());
            }
            if validate_name(&request.name).is_err() {
                request.name.clear();
            }
            if request
                .folder
                .as_ref()
                .is_some_and(|id| !self.folders.iter().any(|f| &f.id == id))
            {
                request.folder = None;
                if request.auth_inherit {
                    request.auth_inherit = false;
                    request.auth = SavedAuth::default();
                }
            }
        }
        self.shared_auth.collections.retain(|id, _| {
            self.folders
                .iter()
                .any(|f| &f.id == id && f.parent.is_none())
        });
        self.view_preferences.sanitize();
        let count = self.requests.len();
        if self
            .active_environment
            .is_some_and(|i| i >= self.environments.len())
        {
            self.active_environment = None;
        }
        self.open_tabs.retain(|index| *index < count);
        self.open_tabs.dedup();
        if self.open_tabs.is_empty() && self.version < 6 && count > 0 {
            self.open_tabs.push(0);
        }
        if !self.open_tabs.contains(&self.active) {
            self.active = self.open_tabs.first().copied().unwrap_or(0);
        }
        if !self.request_height.is_finite() || self.request_height < 100.0 {
            self.request_height = 270.0;
        }
        Some(self)
    }
}

#[cfg(test)]
mod tests;
