use super::*;
use crate::domain::{ApiKeyPlacement, Auth, ScopedAuth};
use std::collections::BTreeMap;
fn saved() -> SavedWorkspace {
    serde_json::from_value(serde_json::json!({"version":6,"folders":[{"id":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","name":"Accounts","parent":null}],"requests":[{"stable_id":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","folder":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","method":"GET","url":"http://127.0.0.1/","headers":[],"body":""}],"open_tabs":[0],"active":0,"request_height":300,"show_compare":true})).unwrap()
}
#[test]
fn scope_literals_never_enter_workspace_or_export_and_references_survive() {
    let mut scopes = ScopedAuth {
        project: Auth::Bearer {
            token: "fixture-project-secret".into(),
        },
        collections: BTreeMap::new(),
    };
    scopes.collections.insert(
        "a".repeat(32),
        Auth::ApiKey {
            name: "X-Key".into(),
            value: "fixture-collection-secret".into(),
            placement: ApiKeyPlacement::Header,
        },
    );
    let mut w = saved();
    w.shared_auth = SavedScopedAuth::from_runtime(&scopes);
    w.requests[0].auth_inherit = true;
    let text = serde_json::to_string(&w.redacted()).unwrap();
    assert!(
        !text.contains("fixture-project-secret") && !text.contains("fixture-collection-secret")
    );
    scopes.project = Auth::Bearer {
        token: "{{project_token}}".into(),
    };
    scopes.collections.insert(
        "a".repeat(32),
        Auth::Bearer {
            token: "{{collection_token}}".into(),
        },
    );
    w.shared_auth = SavedScopedAuth::from_runtime(&scopes);
    let collection = crate::collections::Collection::from_workspace(&w, Some(&"a".repeat(32)))
        .unwrap()
        .redacted();
    assert!(!collection.requests[0].auth_inherit);
    assert_eq!(
        collection.requests[0].auth.token_variable.as_deref(),
        Some("collection_token")
    );
    assert_eq!(w.shared_auth.to_runtime().project, scopes.project);
}
#[test]
fn old_requests_keep_explicit_auth_and_invalid_scope_references_are_redacted() {
    let mut w = saved();
    assert!(!w.requests[0].auth_inherit);
    assert!(w.shared_auth.collections.is_empty());
    w.shared_auth.project.kind = "bearer".into();
    w.shared_auth.project.token_variable = Some("not a variable!".into());
    assert!(w.redacted().shared_auth.project.token_variable.is_none());
    let auth = Auth::Bearer {
        token: "prefix-{{token}}-fixture-secret".into(),
    };
    assert!(SavedAuth::from_auth(&auth).token_variable.is_none());
}
#[test]
fn store_roundtrip_restores_scope_choices_without_literal_credentials() {
    let root = std::env::temp_dir().join(format!("acw-scope-{}", uuid::Uuid::new_v4().simple()));
    let store = Store::new(root.join("workspace.json"));
    let mut w = saved();
    w.shared_auth = SavedScopedAuth::from_runtime(&ScopedAuth {
        project: Auth::Basic {
            username: "user".into(),
            password: "fixture-password".into(),
        },
        collections: BTreeMap::from([("a".repeat(32), Auth::None)]),
    });
    w.requests[0].auth_inherit = true;
    store.save(&w).unwrap();
    let text = std::fs::read_to_string(store.path()).unwrap();
    assert!(!text.contains("fixture-password"));
    let Loaded::Workspace(w) = store.load() else {
        panic!("workspace should restore")
    };
    assert!(w.requests[0].auth_inherit);
    assert!(w.shared_auth.collections.contains_key(&"a".repeat(32)));
    assert_eq!(w.version, FORMAT_VERSION);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn imports_do_not_inherit_destination_auth_and_repaired_links_opt_out() {
    let mut w = saved();
    w.requests[0].auth_inherit = true;
    let mut collection = crate::collections::Collection::from_workspace(&w, None).unwrap();
    collection.requests[0].auth_inherit = true;
    let mut destination = saved();
    destination.shared_auth.project = SavedAuth::from_auth(&Auth::Bearer {
        token: "{{destination_token}}".into(),
    });
    let imported = collection.prepare_import(&destination).unwrap();
    assert!(!imported.requests[0].auth_inherit);
    w.requests[0].folder = Some("missing".into());
    let w = w.sanitized().unwrap();
    assert!(!w.requests[0].auth_inherit);
    assert_eq!(w.requests[0].auth.kind, "none");
}
