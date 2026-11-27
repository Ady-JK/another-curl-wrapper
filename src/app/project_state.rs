//! Lightweight catalog state and suspended per-project runtime sessions.
use super::{organization_undo::OrganizationUndo, request::RequestDraft};
use acw::{
    domain::{Environment, RunHistory, organization::Folder},
    persist::{SavedWorkspace, Store},
    projects::{Catalog, CatalogStore},
};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};
pub(super) struct ProjectSession {
    pub(super) requests: Vec<RequestDraft>,
    pub(super) folders: Vec<Folder>,
    pub(super) shared_auth: acw::domain::ScopedAuth,
    pub(super) tabs: Vec<u64>,
    pub(super) closed_tabs: Vec<u64>,
    pub(super) active: u64,
    pub(super) scratch: Option<u64>,
    pub(super) history: RunHistory,
    pub(super) redirects: HashMap<u64, u64>,
    pub(super) environments: Vec<Environment>,
    pub(super) environment: Option<usize>,
    pub(super) undo: Vec<OrganizationUndo>,
    pub(super) collapsed: HashSet<String>,
    pub(super) collection: Option<String>,
    pub(super) store: Option<Arc<Store>>,
    pub(super) snapshot: Arc<SavedWorkspace>,
    pub(super) revision: u64,
}
pub(super) struct Projects {
    pub catalog: Catalog,
    pub store: Option<Arc<CatalogStore>>,
    pub active: Option<String>,
    pub sessions: HashMap<String, ProjectSession>,
    pub collection: Option<String>,
    pub scratch: Option<u64>,
    pub overview: bool,
    pub loading: bool,
    pub load_generation: u64,
    pub all: bool,
    pub show_trash: bool,
}
impl Projects {
    pub fn new(base: Option<&Store>) -> (Self, Option<String>) {
        let store = base
            .and_then(|s| s.path().parent())
            .map(|p| Arc::new(CatalogStore::new(p.to_owned())));
        let loaded = store.as_ref().map(|s| s.load()).transpose();
        let (catalog,error)=match loaded {Ok(c)=>(c.unwrap_or_default(),None),Err(_)=>(Catalog::default(),Some("Could not read the project catalog. Saving is disabled to preserve it; check the data folder before restarting.".into()))};
        (
            Self {
                catalog,
                store: if error.is_some() { None } else { store },
                active: None,
                sessions: Default::default(),
                collection: None,
                scratch: None,
                overview: false,
                loading: false,
                load_generation: 0,
                all: false,
                show_trash: false,
            },
            error,
        )
    }
}
