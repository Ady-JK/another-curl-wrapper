//! Stable, filesystem-independent identities and a bounded folder tree.
pub mod visible;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

pub const MAX_FOLDER_DEPTH: usize = 16;

pub fn new_id() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}
pub fn valid_id(id: &str) -> bool {
    id.len() == 32
        && id
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
pub fn validate_name(name: &str) -> Result<(), String> {
    if name.trim().is_empty() || name.chars().count() > 160 || name.chars().any(char::is_control) {
        return Err("Use a name of 1–160 characters without control characters.".into());
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Folder {
    pub id: String,
    pub name: String,
    pub parent: Option<String>,
}

pub fn validate_folders(folders: &[Folder]) -> Result<(), String> {
    let mut ids = HashSet::new();
    for folder in folders {
        validate_name(&folder.name)?;
        if !valid_id(&folder.id) || !ids.insert(&folder.id) {
            return Err("Folder identifiers must be valid and unique.".into());
        }
    }
    for folder in folders {
        let mut current = Some(folder.id.as_str());
        let mut seen = HashSet::new();
        while let Some(id) = current {
            if !seen.insert(id) || seen.len() > MAX_FOLDER_DEPTH {
                return Err("Folders contain a cycle or exceed 16 levels.".into());
            }
            let node = folders
                .iter()
                .find(|f| f.id == id)
                .ok_or("A folder refers to a missing parent.")?;
            current = node.parent.as_deref();
        }
    }
    Ok(())
}

/// Stable scope shared by deletion previews and the actual removal.
pub fn subtree_ids(folders: &[Folder], root: &str) -> HashSet<String> {
    if !folders.iter().any(|f| f.id == root) {
        return HashSet::new();
    }
    let mut ids = HashSet::from([root.to_owned()]);
    loop {
        let before = ids.len();
        for folder in folders {
            if folder.parent.as_ref().is_some_and(|p| ids.contains(p)) {
                ids.insert(folder.id.clone());
            }
        }
        if before == ids.len() {
            return ids;
        }
    }
}
pub fn move_folder(folders: &mut [Folder], id: &str, parent: Option<&str>) -> Result<(), String> {
    let i = folders
        .iter()
        .position(|f| f.id == id)
        .ok_or("Folder no longer exists.")?;
    let previous = folders[i].parent.clone();
    folders[i].parent = parent.map(str::to_owned);
    if let Err(error) = validate_folders(folders) {
        folders[i].parent = previous;
        return Err(error);
    }
    Ok(())
}

pub fn folder_path(folders: &[Folder], id: Option<&str>) -> String {
    let mut labels = Vec::new();
    let mut current = id;
    while let Some(id) = current {
        if labels.len() >= MAX_FOLDER_DEPTH {
            break;
        }
        let Some(folder) = folders.iter().find(|f| f.id == id) else {
            break;
        };
        labels.push(folder.name.as_str());
        current = folder.parent.as_deref();
    }
    labels.reverse();
    labels.join(" / ")
}

#[cfg(test)]
mod tests;

pub mod drag;
