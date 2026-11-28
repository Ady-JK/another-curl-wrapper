//! Saving the workspace as the user works, and restoring it at startup. Secrets
//! never reach the file: `Store::save` strips them, and the Auth tab's passwords
//! and tokens are not part of the saved format at all.

use std::sync::Arc;

use acw::persist::{FORMAT_VERSION, SavedAuth, SavedRequest, SavedRow, SavedWorkspace, Store};
use gpui::{App, Context};

use super::AcwApp;
use super::request::RowKind;

/// Turn saving off, for example while taking screenshots, with `ACW_NO_SAVE=1`.
const NO_SAVE_VARIABLE: &str = "ACW_NO_SAVE";

/// Keep the workspace in this folder instead of `~/Library/Application Support/ACW`.
const DATA_DIR_VARIABLE: &str = "ACW_DATA_DIR";

/// Where this run keeps its workspace, or `None` when saving is disabled.
pub(super) fn open_store() -> Option<Arc<Store>> {
    if let Some(directory) = std::env::var_os(DATA_DIR_VARIABLE).filter(|value| !value.is_empty()) {
        return Some(Arc::new(Store::new(
            std::path::Path::new(&directory).join("workspace.json"),
        )));
    }
    let disabled = std::env::var_os(NO_SAVE_VARIABLE).is_some()
        || (cfg!(debug_assertions) && std::env::var_os("ACW_DEBUG_SCRIPT").is_some());
    if disabled {
        return None;
    }
    let root = acw::platform::data_root()?;
    let flavor = if cfg!(feature = "dev-lab") {
        "Development"
    } else {
        "Release"
    };
    Some(Arc::new(Store::new(
        root.join(flavor).join("workspace.json"),
    )))
}

/// Import user drafts from the old shared data file without modifying that file.
pub(super) fn load_initial(store: &Store) -> acw::persist::Loaded {
    use acw::persist::Loaded;
    let loaded = store.load();
    if !matches!(loaded, Loaded::Missing)
        || cfg!(feature = "dev-lab")
        || std::env::var_os(DATA_DIR_VARIABLE).is_some()
    {
        return loaded;
    }
    let Some(legacy) = Store::default_location() else {
        return loaded;
    };
    if !legacy.path().is_file() {
        return loaded;
    }
    match acw::persist::read_legacy_workspace(legacy.path()) {
        Ok((Some(saved), _)) => Loaded::Workspace(saved),
        Ok((None, _)) => Loaded::Missing,
        Err(reason) => Loaded::Unreadable {
            reason,
            backup: None,
        },
    }
}

impl AcwApp {
    /// The workspace as it would be saved (secrets are stripped when written).
    pub(super) fn snapshot(&self, cx: &App) -> SavedWorkspace {
        let indexes: std::collections::HashMap<_, _> = self
            .requests
            .iter()
            .filter(|d| Some(d.id) != self.projects.scratch)
            .enumerate()
            .map(|(i, d)| (d.id, i))
            .collect();
        let index_of = |id: u64| indexes.get(&id).copied();

        let requests = self
            .requests
            .iter()
            .filter(|d| Some(d.id) != self.projects.scratch)
            .map(|draft| SavedRequest {
                body_settings: Some(draft.body_editor.snapshot(cx, true)),
                auth_inherit: draft.auth.inherit,
                stable_id: draft.stable_id.clone(),
                name: draft.name.clone(),
                folder: draft.folder.clone(),
                method: draft.method.as_str().to_owned(),
                url: draft.url.read(cx).text().to_owned(),
                headers: draft
                    .key_values(RowKind::Header, cx)
                    .into_iter()
                    .map(|row| SavedRow {
                        enabled: row.enabled,
                        key: row.key,
                        value: row.value,
                    })
                    .collect(),
                body: draft.body.read(cx).text().to_owned(),
                verify_tls: draft.verify_tls,
                follow_redirects: draft.follow_redirects,
                timeout: draft.timeout.read(cx).text().to_owned(),
                response_limit_mib: draft.response_limit.read(cx).text().to_owned(),
                // Only the shape: the password, token, and key value are not saved.
                auth: SavedAuth {
                    kind: draft.auth.kind.key().to_owned(),
                    username: draft.auth.username.read(cx).text().to_owned(),
                    key_name: draft.auth.key_name.read(cx).text().to_owned(),
                    key_placement: draft.auth.placement.key().to_owned(),
                    password_variable: acw::domain::variable_reference(
                        draft.auth.password.read(cx).text(),
                    )
                    .map(str::to_owned),
                    token_variable: acw::domain::variable_reference(
                        draft.auth.token.read(cx).text(),
                    )
                    .map(str::to_owned),
                    key_value_variable: acw::domain::variable_reference(
                        draft.auth.key_value.read(cx).text(),
                    )
                    .map(str::to_owned),
                },
            })
            .collect();

        SavedWorkspace {
            shared_auth: acw::persist::SavedScopedAuth::from_runtime(&self.shared_auth),
            view_preferences: self.view_preferences.clone(),
            folders: self.folders.clone(),
            version: FORMAT_VERSION,
            requests,
            open_tabs: self
                .open_tabs
                .iter()
                .filter_map(|id| index_of(*id))
                .collect(),
            active: index_of(self.active).unwrap_or(0),
            request_height: f32::from(self.request_height),
            show_compare: self.show_compare,
            vim: self.vim,
            environments: self.environments.clone(),
            active_environment: self.active_environment,
        }
    }

    /// Rebuilds the workspace from a saved one.
    pub(super) fn restore(&mut self, saved: SavedWorkspace, cx: &mut Context<Self>) {
        self.shared_auth = saved.shared_auth.to_runtime();
        let mut ids = Vec::new();
        for request in &saved.requests {
            let id = self.restore_draft(request, cx);
            ids.push(id);
        }

        self.open_tabs = saved
            .open_tabs
            .iter()
            .filter_map(|index| ids.get(*index).copied())
            .collect();
        self.active = ids
            .get(saved.active)
            .copied()
            .or_else(|| self.open_tabs.first().copied())
            .unwrap_or_default();
        self.folders = saved.folders;
        self.environments = saved.environments;
        self.active_environment = saved.active_environment;
    }
}
