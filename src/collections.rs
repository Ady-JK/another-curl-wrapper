//! Explicit local collections. No networking, execution, watching or implicit workspace replacement.
mod directory;
mod io;
use crate::{
    domain::{
        Environment, Method,
        organization::{Folder, new_id, valid_id, validate_folders, validate_name},
        validate_environment,
    },
    persist::{FORMAT_VERSION, SavedRequest, SavedWorkspace},
};
pub use io::{export_directory, import_directory};
use std::collections::{HashMap, HashSet};

pub const COLLECTION_VERSION: u32 = 1;
pub const REQUEST_LIMIT: u64 = 8 * 1024 * 1024;
pub const MANIFEST_LIMIT: u64 = 4 * 1024 * 1024;
pub const TOTAL_LIMIT: u64 = 64 * 1024 * 1024;
pub const ITEM_LIMIT: usize = 1000;

#[derive(Clone)]
pub struct Collection {
    pub name: String,
    pub folders: Vec<Folder>,
    pub requests: Vec<SavedRequest>,
    pub environments: Vec<Environment>,
    pub active_environment: Option<usize>,
}
impl Collection {
    pub fn validate(&self) -> Result<(), String> {
        validate_name(&self.name)?;
        if self.requests.len() > ITEM_LIMIT
            || self.folders.len() > ITEM_LIMIT
            || self.environments.len() > 100
        {
            return Err(
                "Collection exceeds 1000 requests, 1000 folders or 100 environments.".into(),
            );
        }
        validate_folders(&self.folders)?;
        let folder_ids: HashSet<_> = self.folders.iter().map(|f| f.id.as_str()).collect();
        let mut ids = folder_ids.clone();
        for r in &self.requests {
            if let Some(body) = &r.body_settings {
                body.validate()?;
            }
            if !valid_id(&r.stable_id) || !ids.insert(&r.stable_id) {
                return Err("Request identifiers must be valid and unique.".into());
            }
            if !r.name.is_empty() {
                validate_name(&r.name)?;
            }
            if r.folder
                .as_deref()
                .is_some_and(|id| !folder_ids.contains(id))
            {
                return Err("A request refers to a missing folder.".into());
            }
            if Method::parse(&r.method).is_none() {
                return Err("Collection contains an unsupported HTTP method.".into());
            }
            if !["none", "basic", "bearer", "apikey"].contains(&r.auth.kind.as_str())
                || !["header", "query"].contains(&r.auth.key_placement.as_str())
            {
                return Err("Collection contains an unsupported authentication type.".into());
            }
        }
        let mut names = HashSet::new();
        for e in &self.environments {
            validate_environment(e)?;
            if !names.insert(&e.name) {
                return Err("Environment names must be unique.".into());
            }
        }
        if self
            .active_environment
            .is_some_and(|i| i >= self.environments.len())
        {
            return Err("Collection selects a missing environment.".into());
        }
        Ok(())
    }
    pub fn as_workspace(&self) -> SavedWorkspace {
        SavedWorkspace {
            shared_auth: Default::default(),
            view_preferences: Default::default(),
            version: FORMAT_VERSION,
            folders: self.folders.clone(),
            requests: self.requests.clone(),
            environments: self.environments.clone(),
            active_environment: self.active_environment,
            open_tabs: if self.requests.is_empty() {
                vec![]
            } else {
                vec![0]
            },
            active: 0,
            request_height: 300.,
            show_compare: true,
            vim: false,
        }
    }
    pub fn redacted(&self) -> Self {
        let saved = self.as_workspace().redacted();
        Self {
            name: self.name.clone(),
            folders: saved.folders,
            requests: saved.requests,
            environments: saved.environments,
            active_environment: saved.active_environment,
        }
    }
    /// Export all requests, or the contents of one folder. The chosen folder becomes the collection name.
    pub fn from_workspace(saved: &SavedWorkspace, scope: Option<&str>) -> Result<Self, String> {
        let mut c = Self {
            name: "ACW collection".into(),
            folders: saved.folders.clone(),
            requests: saved.requests.clone(),
            environments: saved.environments.clone(),
            active_environment: saved.active_environment,
        };
        // Freeze inherited choices at the explicit export boundary. Imported requests
        // must never pick up unrelated destination-project credentials automatically.
        let scopes = saved.shared_auth.to_runtime();
        for request in &mut c.requests {
            if request.auth_inherit {
                request.auth = crate::persist::SavedAuth::from_auth(
                    scopes
                        .resolve(None, request.folder.as_deref(), &saved.folders)?
                        .auth,
                );
                request.auth_inherit = false;
            }
        }
        if let Some(id) = scope {
            c.name = saved
                .folders
                .iter()
                .find(|f| f.id == id)
                .ok_or("Folder no longer exists.")?
                .name
                .clone();
            let mut included = HashSet::from([id.to_owned()]);
            loop {
                let count = included.len();
                for f in &saved.folders {
                    if f.parent.as_ref().is_some_and(|p| included.contains(p)) {
                        included.insert(f.id.clone());
                    }
                }
                if count == included.len() {
                    break;
                }
            }
            c.requests
                .retain(|r| r.folder.as_ref().is_some_and(|p| included.contains(p)));
            c.folders.retain(|f| f.id != id && included.contains(&f.id));
            for f in &mut c.folders {
                if f.parent.as_deref() == Some(id) {
                    f.parent = None;
                }
            }
            for r in &mut c.requests {
                if r.folder.as_deref() == Some(id) {
                    r.folder = None;
                }
            }
        }
        c.validate()?;
        Ok(c)
    }
    /// Prepare an additive import transaction, remapping collisions before any UI state changes.
    pub fn prepare_import(self, existing: &SavedWorkspace) -> Result<Self, String> {
        let used: HashSet<_> = existing
            .requests
            .iter()
            .map(|r| r.stable_id.clone())
            .chain(existing.folders.iter().map(|f| f.id.clone()))
            .collect();
        let names: HashSet<_> = existing
            .environments
            .iter()
            .map(|e| e.name.clone())
            .collect();
        self.prepare_merge(used, names)
    }
    /// Metadata-only merge avoids copying request bodies and secret values on the UI thread.
    pub fn prepare_merge(
        mut self,
        mut used: HashSet<String>,
        mut names: HashSet<String>,
    ) -> Result<Self, String> {
        self.validate()?;
        let mut mapping = HashMap::new();
        for id in self
            .folders
            .iter()
            .map(|f| &f.id)
            .chain(self.requests.iter().map(|r| &r.stable_id))
        {
            let replacement = if used.insert(id.clone()) {
                id.clone()
            } else {
                new_id()
            };
            used.insert(replacement.clone());
            mapping.insert(id.clone(), replacement);
        }
        let root = new_id();
        for f in &mut self.folders {
            f.id = mapping[&f.id].clone();
            f.parent = Some(
                f.parent
                    .as_ref()
                    .map(|id| mapping[id].clone())
                    .unwrap_or_else(|| root.clone()),
            );
        }
        for r in &mut self.requests {
            r.auth_inherit = false;
            r.stable_id = mapping[&r.stable_id].clone();
            r.folder = Some(
                r.folder
                    .as_ref()
                    .map(|id| mapping[id].clone())
                    .unwrap_or_else(|| root.clone()),
            );
        }
        self.folders.insert(
            0,
            Folder {
                id: root,
                name: self.name.clone(),
                parent: None,
            },
        );
        for e in &mut self.environments {
            let mut base = e.name.clone();
            while base.len() > 60 {
                base.pop();
            }
            let mut suffix = 2;
            while !names.insert(e.name.clone()) {
                e.name = format!("{} ({suffix})", base);
                suffix += 1;
            }
        }
        self.validate()?;
        Ok(self)
    }
}
#[cfg(test)]
mod tests;
