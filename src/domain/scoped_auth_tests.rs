use super::*;
use std::collections::BTreeMap;
fn bearer(value: &str) -> Auth {
    Auth::Bearer {
        token: value.into(),
    }
}
fn folders() -> Vec<organization::Folder> {
    vec![
        organization::Folder {
            id: "a".repeat(32),
            name: "Accounts".into(),
            parent: None,
        },
        organization::Folder {
            id: "b".repeat(32),
            name: "Nested".into(),
            parent: Some("a".repeat(32)),
        },
        organization::Folder {
            id: "c".repeat(32),
            name: "Other".into(),
            parent: None,
        },
    ]
}
#[test]
fn request_then_collection_then_project_and_nested_folders_share_the_collection() {
    let mut scopes = ScopedAuth {
        project: bearer("fixture-project"),
        collections: BTreeMap::new(),
    };
    let f = folders();
    assert!(scopes.resolve(None, Some(&f[1].id), &f).unwrap().auth == &bearer("fixture-project"));
    scopes
        .collections
        .insert(f[0].id.clone(), bearer("fixture-collection"));
    let selected = scopes.resolve(None, Some(&f[1].id), &f).unwrap();
    assert!(selected.auth == &bearer("fixture-collection"));
    assert_eq!(selected.origin, AuthOrigin::Collection(f[0].id.clone()));
    let request = bearer("fixture-request");
    assert!(
        scopes
            .resolve(Some(&request), Some(&f[1].id), &f)
            .unwrap()
            .auth
            == &request
    );
    assert!(scopes.resolve(None, Some(&f[2].id), &f).unwrap().auth == &scopes.project);
}
#[test]
fn explicit_no_auth_and_empty_credentials_stop_fallback() {
    let mut scopes = ScopedAuth {
        project: bearer("fixture-project"),
        collections: BTreeMap::new(),
    };
    let f = folders();
    assert!(matches!(
        scopes
            .resolve(Some(&Auth::None), Some(&f[0].id), &f)
            .unwrap()
            .auth,
        Auth::None
    ));
    scopes.collections.insert(f[0].id.clone(), Auth::None);
    assert!(matches!(
        scopes.resolve(None, Some(&f[1].id), &f).unwrap().auth,
        Auth::None
    ));
    scopes.collections.insert(f[0].id.clone(), bearer(""));
    assert!(scopes.resolve(None, Some(&f[1].id), &f).unwrap().auth == &bearer(""));
}
#[test]
fn invalid_collection_paths_do_not_fall_back_to_project_credentials() {
    let scopes = ScopedAuth {
        project: bearer("fixture-project"),
        collections: BTreeMap::new(),
    };
    let mut f = folders();
    assert!(scopes.resolve(None, Some("missing"), &f).is_err());
    f[0].parent = Some(f[1].id.clone());
    assert!(scopes.resolve(None, Some(&f[1].id), &f).is_err());
}
#[test]
fn scope_debug_never_exposes_secret_values() {
    let s = ScopedAuth {
        project: bearer("fixture-project"),
        collections: BTreeMap::from([(
            "a".repeat(32),
            Auth::Basic {
                username: "user".into(),
                password: "fixture-password".into(),
            },
        )]),
    };
    let text = format!("{s:?}");
    assert!(!text.contains("fixture-project") && !text.contains("fixture-password"));
}
