//! Small project catalog. Request bodies are loaded only when a project is opened.
mod preferences;
use crate::domain::organization::{Folder, new_id, valid_id, validate_name};
use crate::persist::{FORMAT_VERSION, SavedWorkspace, Store};
pub use preferences::Preferences;
use serde::{Deserialize, Serialize};
use std::{
    io::{self, Read, Write},
    path::PathBuf,
};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub last_opened: u64,
    #[serde(default)]
    pub requests: usize,
    #[serde(default)]
    pub collections: usize,
}
impl Project {
    pub fn summary(&self) -> String {
        format!(
            "{} collection{} · {} request{}",
            self.collections,
            if self.collections == 1 { "" } else { "s" },
            self.requests,
            if self.requests == 1 { "" } else { "s" }
        )
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Catalog {
    #[serde(default)]
    pub preferences: Preferences,
    pub version: u32,
    pub projects: Vec<Project>,
    /// Recoverable project removal. Workspace paths and stable IDs are preserved.
    #[serde(default)]
    pub trashed_projects: Vec<Project>,
}
impl Default for Catalog {
    fn default() -> Self {
        Self {
            preferences: Default::default(),
            version: 1,
            projects: Vec::new(),
            trashed_projects: Vec::new(),
        }
    }
}
impl Catalog {
    pub fn validate(&self) -> Result<(), String> {
        if self.version != 1 || self.projects.len() + self.trashed_projects.len() > 1000 {
            return Err("Unsupported or oversized project catalog.".into());
        }
        let mut ids = std::collections::HashSet::new();
        for p in self.projects.iter().chain(&self.trashed_projects) {
            validate_name(&p.name)?;
            if !valid_id(&p.id) || !ids.insert(&p.id) {
                return Err("Invalid project identifier.".into());
            }
        }
        Ok(())
    }
    pub fn create(&mut self, name: &str, now: u64) -> Result<String, String> {
        validate_name(name)?;
        if self.projects.len() + self.trashed_projects.len() >= 1000 {
            return Err("Project limit reached (1000).".into());
        }
        let id = new_id();
        self.projects.push(Project {
            id: id.clone(),
            name: name.trim().into(),
            last_opened: now,
            requests: 0,
            collections: 0,
        });
        Ok(id)
    }
    pub fn rename(&mut self, id: &str, name: &str) -> Result<(), String> {
        validate_name(name)?;
        self.projects
            .iter_mut()
            .find(|p| p.id == id)
            .ok_or("Project no longer exists.")?
            .name = name.trim().into();
        Ok(())
    }
    pub fn touch(&mut self, id: &str, now: u64) {
        if let Some(p) = self.projects.iter_mut().find(|p| p.id == id) {
            p.last_opened = now;
        }
    }
    /// Only a catalog with no active or removed projects may seed/migrate examples.
    pub fn is_pristine(&self) -> bool {
        self.projects.is_empty() && self.trashed_projects.is_empty()
    }
    pub fn trash(&mut self, id: &str) -> Result<(), String> {
        let index = self
            .projects
            .iter()
            .position(|p| p.id == id)
            .ok_or("Project no longer exists.")?;
        self.trashed_projects.push(self.projects.remove(index));
        Ok(())
    }
    pub fn restore_project(&mut self, id: &str) -> Result<(), String> {
        let index = self
            .trashed_projects
            .iter()
            .position(|p| p.id == id)
            .ok_or("Project is not in Trash.")?;
        self.projects.push(self.trashed_projects.remove(index));
        Ok(())
    }
    pub fn recent(&self) -> Vec<&Project> {
        let mut p: Vec<_> = self.projects.iter().collect();
        p.sort_by(|a, b| b.last_opened.cmp(&a.last_opened).then(a.name.cmp(&b.name)));
        p
    }
}
pub struct CatalogStore {
    root: PathBuf,
    revision: std::sync::Mutex<u64>,
}
impl CatalogStore {
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            revision: std::sync::Mutex::new(0),
        }
    }
    pub fn workspace(&self, id: &str) -> io::Result<Store> {
        if !valid_id(id) {
            return Err(io::Error::other("Invalid project identifier"));
        }
        Ok(Store::new(
            self.root.join("projects").join(id).join("workspace.json"),
        ))
    }
    pub fn load(&self) -> io::Result<Catalog> {
        let file = match std::fs::File::open(self.root.join("projects.json")) {
            Ok(f) => f,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Catalog::default()),
            Err(e) => return Err(e),
        };
        let mut bytes = Vec::new();
        file.take(1024 * 1024 + 1).read_to_end(&mut bytes)?;
        if bytes.len() > 1024 * 1024 {
            return Err(io::Error::other("Project catalog exceeds 1 MiB"));
        }
        let mut c: Catalog = serde_json::from_slice(&bytes).map_err(io::Error::other)?;
        c.validate().map_err(io::Error::other)?;
        c.preferences.sanitize();
        Ok(c)
    }
    pub fn save(&self, c: &Catalog) -> io::Result<()> {
        let revision = *self
            .revision
            .lock()
            .map_err(|_| io::Error::other("Project writer lock failed"))?
            + 1;
        self.save_at_revision(c, revision).map(|_| ())
    }
    pub fn save_at_revision(&self, c: &Catalog, revision: u64) -> io::Result<bool> {
        c.validate().map_err(io::Error::other)?;
        let mut latest = self
            .revision
            .lock()
            .map_err(|_| io::Error::other("Project writer lock failed"))?;
        if revision <= *latest {
            return Ok(false);
        }
        c.validate().map_err(io::Error::other)?;
        crate::platform::private_fs::create_dir(&self.root, true)?;
        let path = self.root.join("projects.json");
        let temp = self.root.join(format!("{}.tmp", new_id()));
        let result = (|| {
            let mut f = crate::platform::private_fs::new_file(&temp)?;
            f.write_all(&serde_json::to_vec_pretty(c).map_err(io::Error::other)?)?;
            f.sync_all()?;
            drop(f);
            std::fs::rename(&temp, path)
        })();
        if result.is_err() {
            let _ = std::fs::remove_file(temp);
        } else {
            *latest = revision;
        }
        result.map(|_| true)
    }
}
/// Root folders are collections. Old unfiled requests get one named collection.
pub fn normalize_collections(w: &mut SavedWorkspace) {
    if w.requests.iter().any(|r| r.folder.is_none()) {
        let id = new_id();
        w.folders.push(Folder {
            id: id.clone(),
            name: "Requests".into(),
            parent: None,
        });
        for r in &mut w.requests {
            if r.folder.is_none() {
                r.folder = Some(id.clone());
            }
        }
    }
    w.version = FORMAT_VERSION;
}
pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
#[cfg(test)]
mod tests;
#[cfg(test)]
mod trash_tests;
