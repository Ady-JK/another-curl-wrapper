use super::*;
fn request(url: &str) -> SavedRequest {
    serde_json::from_value(serde_json::json!({"method":"GET","url":url,"headers":[],"body":""}))
        .unwrap()
}
fn workspace(requests: Vec<SavedRequest>) -> SavedWorkspace {
    SavedWorkspace {
        shared_auth: Default::default(),
        view_preferences: Default::default(),
        version: FORMAT_VERSION,
        folders: vec![],
        requests,
        open_tabs: vec![0, 1, 2],
        active: 2,
        request_height: 300.,
        show_compare: true,
        vim: false,
        environments: vec![],
        active_environment: None,
    }
}
#[test]
fn migration_excludes_only_untouched_starters_and_reindexes_tabs() {
    let mut custom = request("http://127.0.0.1:8080/echo");
    custom.name = "My local request".into();
    let saved = workspace(vec![
        request("http://127.0.0.1:8080/delay/500"),
        custom,
        request("https://api.example.test/users"),
    ]);
    let (saved, count) = remove_legacy_examples(saved);
    assert_eq!(count, 1);
    let saved = saved.unwrap();
    assert_eq!(saved.requests.len(), 2);
    assert_eq!(saved.requests[0].name, "My local request");
    assert_eq!(saved.open_tabs, vec![0, 1]);
    assert_eq!(saved.active, 1);
}
#[test]
fn named_edited_or_authenticated_local_requests_are_user_work() {
    for change in 0..5 {
        let mut r = request("http://127.0.0.1:8080/delay/500");
        match change {
            0 => r.name = "Mine".into(),
            1 => r.body = "payload".into(),
            2 => r.timeout = "5".into(),
            3 => r.auth.kind = "bearer".into(),
            _ => r.follow_redirects = true,
        }
        let (saved, count) = remove_legacy_examples(workspace(vec![r]));
        assert_eq!(count, 0);
        assert_eq!(saved.unwrap().requests.len(), 1);
    }
}
#[test]
fn all_examples_become_a_fresh_workspace_and_original_file_is_untouched() {
    let root = std::env::temp_dir().join(format!(
        "acw-migration-{}",
        crate::domain::organization::new_id()
    ));
    std::fs::create_dir(&root).unwrap();
    let path = root.join("workspace.json");
    let bytes =
        serde_json::to_vec(&workspace(vec![request("http://127.0.0.1:8080/nope")])).unwrap();
    std::fs::write(&path, &bytes).unwrap();
    let (saved, count) = read_legacy_workspace(&path).unwrap();
    assert!(saved.is_none());
    assert_eq!(count, 1);
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    std::fs::write(&path, b"invalid fixture").unwrap();
    assert!(read_legacy_workspace(&path).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), b"invalid fixture");
    std::fs::remove_dir_all(root).unwrap();
}
