//! Authentication inheritance is explicit, deterministic and independent of UI/storage.
use super::{
    Auth,
    organization::{Folder, MAX_FOLDER_DEPTH},
};
use std::collections::{BTreeMap, HashSet};
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScopedAuth {
    pub project: Auth,
    pub collections: BTreeMap<String, Auth>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthOrigin {
    Request,
    Collection(String),
    Project,
}
pub struct EffectiveAuth<'a> {
    pub auth: &'a Auth,
    pub origin: AuthOrigin,
}
pub fn collection_root<'a>(
    folders: &'a [Folder],
    folder: Option<&str>,
) -> Result<Option<&'a str>, String> {
    let Some(mut id) = folder else {
        return Ok(None);
    };
    let mut seen = HashSet::new();
    loop {
        if !seen.insert(id) || seen.len() > MAX_FOLDER_DEPTH {
            return Err("Collection path is cyclic or too deep.".into());
        }
        let item = folders
            .iter()
            .find(|f| f.id == id)
            .ok_or("The request refers to a missing collection or folder.")?;
        match item.parent.as_deref() {
            None => return Ok(Some(&item.id)),
            Some(parent) => id = parent,
        }
    }
}
impl ScopedAuth {
    pub fn resolve<'a>(
        &'a self,
        request: Option<&'a Auth>,
        folder: Option<&str>,
        folders: &[Folder],
    ) -> Result<EffectiveAuth<'a>, String> {
        if let Some(auth) = request {
            return Ok(EffectiveAuth {
                auth,
                origin: AuthOrigin::Request,
            });
        }
        if let Some(root) = collection_root(folders, folder)? {
            if let Some(auth) = self.collections.get(root) {
                return Ok(EffectiveAuth {
                    auth,
                    origin: AuthOrigin::Collection(root.to_owned()),
                });
            }
        }
        Ok(EffectiveAuth {
            auth: &self.project,
            origin: AuthOrigin::Project,
        })
    }
}
