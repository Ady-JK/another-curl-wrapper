use super::*;
#[test]
fn names_never_become_paths_and_recent_order_is_measured() {
    let mut c = Catalog::default();
    let a = c.create("Accounts / API", 10).unwrap();
    let b = c.create("Payments", 20).unwrap();
    assert!(crate::domain::organization::valid_id(&a));
    assert_ne!(a, b);
    c.touch(&a, 30);
    assert_eq!(c.recent()[0].id, a);
    assert!(c.rename(&a, "\n").is_err());
    c.rename(&a, "Accounts").unwrap();
    assert_eq!(c.projects[0].name, "Accounts");
}
#[test]
fn migration_keeps_requests_and_folders_and_zero_open_tabs() {
    let mut w: crate::persist::SavedWorkspace = serde_json::from_value(serde_json::json!({"version":5,"requests":[],"folders":[],"open_tabs":[],"active":0,"request_height":300,"show_compare":true})).unwrap();
    normalize_collections(&mut w);
    assert!(w.folders.is_empty());
    assert!(w.requests.is_empty());
    assert!(w.open_tabs.is_empty());
    assert!(w.sanitized().is_some());
}
#[test]
fn catalog_roundtrip_is_atomic_and_rejects_traversal() {
    let root = std::env::temp_dir().join(format!("acw-catalog-{}", uuid::Uuid::new_v4().simple()));
    let store = CatalogStore::new(root.clone());
    let mut c = Catalog::default();
    c.create("Demo", 1).unwrap();
    store.save(&c).unwrap();
    assert_eq!(store.load().unwrap(), c);
    assert!(store.workspace("../workspace").is_err());
    let mut bad = c.clone();
    bad.projects[0].id = "../outside".into();
    assert!(store.save(&bad).is_err());
    assert_eq!(store.load().unwrap(), c);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn global_preferences_survive_without_any_project() {
    let mut c = Catalog::default();
    c.preferences.view.sidebar_collapsed = true;
    c.preferences.vim = true;
    let restored: Catalog = serde_json::from_slice(&serde_json::to_vec(&c).unwrap()).unwrap();
    assert!(restored.projects.is_empty());
    assert!(restored.preferences.view.sidebar_collapsed && restored.preferences.vim);
    let old: Catalog = serde_json::from_str(r#"{"version":1,"projects":[]}"#).unwrap();
    assert_eq!(old.preferences, Preferences::default());
}
