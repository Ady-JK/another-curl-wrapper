use super::*;

#[test]
fn trash_is_recoverable_and_keeps_project_identity_and_metadata() {
    let mut c = Catalog::default();
    let a = c.create("Accounts", 10).unwrap();
    let b = c.create("Orders", 20).unwrap();
    c.projects[0].requests = 7;
    c.projects[0].collections = 2;
    let original = c.projects[0].clone();
    c.trash(&a).unwrap();
    assert_eq!(
        c.recent().iter().map(|p| &p.id).collect::<Vec<_>>(),
        vec![&b]
    );
    assert_eq!(c.trashed_projects, vec![original.clone()]);
    let snapshot = c.clone();
    assert!(c.trash(&a).is_err());
    assert!(c.restore_project(&b).is_err());
    assert_eq!(c, snapshot);
    assert!(c.rename(&a, "Changed while trashed").is_err());
    c.restore_project(&a).unwrap();
    assert_eq!(c.projects.last(), Some(&original));
    assert!(c.trashed_projects.is_empty());
}

#[test]
fn trash_survives_restart_without_erasing_or_rewriting_workspace() {
    let root = std::env::temp_dir().join(format!("acw-trash-{}", new_id()));
    let store = CatalogStore::new(root.clone());
    let mut c = Catalog::default();
    let id = c.create("My APIs", 4).unwrap();
    let workspace = store.workspace(&id).unwrap();
    std::fs::create_dir_all(workspace.path().parent().unwrap()).unwrap();
    // Opaque stand-in confirms catalog operations never touch workspace bytes.
    std::fs::write(workspace.path(), b"workspace remains untouched").unwrap();
    store.save_at_revision(&c, 1).unwrap();
    c.trash(&id).unwrap();
    store.save_at_revision(&c, 3).unwrap();
    let mut stale = c.clone();
    stale.restore_project(&id).unwrap();
    assert!(!store.save_at_revision(&stale, 2).unwrap());
    let mut reopened = CatalogStore::new(root.clone()).load().unwrap();
    assert!(reopened.projects.is_empty());
    assert_eq!(reopened.trashed_projects[0].id, id);
    assert!(!reopened.is_pristine());
    reopened.restore_project(&id).unwrap();
    assert_eq!(
        std::fs::read(workspace.path()).unwrap(),
        b"workspace remains untouched"
    );
    assert_eq!(reopened.projects[0].id, id);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn trash_ids_names_and_capacity_are_validated_together() {
    let mut c = Catalog::default();
    let id = c.create("API", 1).unwrap();
    c.trashed_projects.push(c.projects[0].clone());
    assert!(c.validate().is_err());
    c.projects.clear();
    c.trashed_projects[0].id = "../outside".into();
    assert!(c.validate().is_err());
    c.trashed_projects[0].id = id;
    c.trashed_projects[0].name = "\n".into();
    assert!(c.validate().is_err());
    c.trashed_projects.clear();
    for _ in 0..1000 {
        let id = c.create("API", 0).unwrap();
        c.trash(&id).unwrap();
    }
    assert!(c.validate().is_ok());
    assert!(c.create("One too many", 1).is_err());
    let id = c.trashed_projects[0].id.clone();
    c.restore_project(&id).unwrap();
    assert!(c.validate().is_ok());
}

#[test]
fn existing_catalogs_default_to_empty_trash() {
    let old: Catalog = serde_json::from_str(r#"{"version":1,"projects":[]}"#).unwrap();
    assert!(old.trashed_projects.is_empty());
    assert!(old.is_pristine());
    old.validate().unwrap();
}
