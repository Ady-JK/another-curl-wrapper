use super::*;

fn request(url: &str) -> SavedRequest {
    SavedRequest {
        body_settings: None,
        auth_inherit: false,
        stable_id: String::new(),
        name: String::new(),
        folder: None,
        method: "POST".to_owned(),
        url: url.to_owned(),
        headers: vec![
            SavedRow {
                enabled: true,
                key: "Authorization".to_owned(),
                value: "Bearer hunter2".to_owned(),
            },
            SavedRow {
                enabled: false,
                key: "Accept".to_owned(),
                value: "application/json".to_owned(),
            },
        ],
        body: r#"{"password":"hunter2","name":"ann"}"#.to_owned(),
        verify_tls: false,
        follow_redirects: true,
        timeout: "30".to_owned(),
        response_limit_mib: "256".into(),
        auth: SavedAuth::default(),
    }
}

fn workspace(requests: Vec<SavedRequest>) -> SavedWorkspace {
    SavedWorkspace {
        shared_auth: Default::default(),
        view_preferences: Default::default(),
        folders: Vec::new(),
        version: FORMAT_VERSION,
        requests,
        open_tabs: vec![0],
        active: 0,
        request_height: 300.0,
        show_compare: true,
        vim: false,
        environments: Vec::new(),
        active_environment: None,
    }
}

#[test]
fn redaction_removes_secrets_everywhere_and_keeps_the_rest() {
    let saved = workspace(vec![request("https://u:pw@h/p?token=abc&page=2")]).redacted();
    let text = serde_json::to_string(&saved).expect("serializes");

    for secret in ["hunter2", "abc", "pw@"] {
        assert!(!text.contains(secret), "{secret} leaked into {text}");
    }
    let request = &saved.requests[0];
    assert_eq!(request.url, "https://h/p?token=&page=2");
    assert_eq!(request.headers[0].value, "");
    assert_eq!(request.headers[1].value, "application/json");
    assert!(!request.headers[1].enabled, "enabled flags survive");
    assert!(!request.verify_tls && request.follow_redirects);
    assert!(request.body.contains("ann"));
}

#[test]
fn environment_values_are_redacted_without_persisting_resolved_secrets() {
    use crate::domain::Variable;
    let mut saved = workspace(vec![request("{{base_url}}/echo")]);
    saved.environments = vec![Environment {
        name: "Local".into(),
        variables: vec![
            Variable {
                name: "token".into(),
                value: "PRIVATE_TOKEN".into(),
                secret: false,
            },
            Variable {
                name: "custom".into(),
                value: "PRIVATE_CUSTOM".into(),
                secret: true,
            },
            Variable {
                name: "base_url".into(),
                value: "https://user:PRIVATE_PASS@127.0.0.1/?token=PRIVATE_QUERY".into(),
                secret: false,
            },
            Variable {
                name: "payload".into(),
                value: "{\"password\":\"PRIVATE_BODY\"}".into(),
                secret: false,
            },
            Variable {
                name: "reference".into(),
                value: "{{token}}".into(),
                secret: false,
            },
        ],
    }];
    saved.active_environment = Some(0);
    let redacted = saved.redacted();
    let text = serde_json::to_string(&redacted).unwrap();
    assert!(!text.contains("PRIVATE_"));
    assert!(text.contains("{{token}}"));
    assert!(redacted.environments[0].variables[0].secret);
}

#[test]
fn old_workspaces_load_without_environments_and_bad_selection_is_repaired() {
    let mut value = serde_json::to_value(workspace(vec![request("http://127.0.0.1/")])).unwrap();
    value["version"] = 1.into();
    value.as_object_mut().unwrap().remove("environments");
    value.as_object_mut().unwrap().remove("active_environment");
    let old: SavedWorkspace = serde_json::from_value(value).unwrap();
    assert!(old.environments.is_empty() && old.active_environment.is_none());
    let mut saved = old;
    saved.active_environment = Some(99);
    assert!(saved.sanitized().unwrap().active_environment.is_none());
}

#[test]
fn a_workspace_round_trips_through_json() {
    let original = workspace(vec![request("http://h/")]).redacted();
    let text = serde_json::to_string(&original).expect("serializes");
    let restored: SavedWorkspace = serde_json::from_str(&text).expect("parses");
    assert_eq!(restored, original);
}

#[test]
fn fields_added_later_default_sensibly_when_missing() {
    let text = r#"{"version":1,"requests":[{"method":"GET","url":"http://h/","headers":[],"body":""}],
                   "open_tabs":[0],"active":0,"request_height":300.0,"show_compare":true}"#;
    let restored: SavedWorkspace = serde_json::from_str(text).expect("parses");
    let request = &restored.requests[0];
    assert!(request.verify_tls, "verification defaults to on");
    assert!(!request.follow_redirects);
    assert_eq!(request.auth.kind, "none");
    assert_eq!(request.response_limit_mib, "256");
}

#[test]
fn sanitizing_repairs_tab_indexes_and_layout() {
    let mut broken = workspace(vec![request("http://a/"), request("http://b/")]);
    broken.open_tabs = vec![5, 1, 1, 9];
    broken.active = 0;
    broken.request_height = f32::NAN;

    let fixed = broken.sanitized().expect("has requests");
    assert_eq!(fixed.open_tabs, vec![1]);
    assert_eq!(fixed.active, 1, "the active tab must be an open one");
    assert_eq!(fixed.request_height, 270.0);
}

#[test]
fn a_workspace_can_restore_with_every_tab_closed() {
    let mut saved = workspace(vec![request("http://a/")]);
    saved.open_tabs.clear();
    assert!(
        saved
            .sanitized()
            .expect("has requests")
            .open_tabs
            .is_empty()
    );
}

#[test]
fn an_empty_project_restores_without_inventing_requests() {
    assert!(workspace(vec![]).sanitized().is_some());
}

#[test]
fn legacy_workspaces_gain_stable_ids_and_keep_requests() {
    let mut value = serde_json::to_value(workspace(vec![
        request("http://127.0.0.1/a"),
        request("http://127.0.0.1/b"),
    ]))
    .unwrap();
    value["version"] = 3.into();
    value.as_object_mut().unwrap().remove("folders");
    for r in value["requests"].as_array_mut().unwrap() {
        for key in ["stable_id", "name", "folder"] {
            r.as_object_mut().unwrap().remove(key);
        }
    }
    let saved: SavedWorkspace = serde_json::from_value(value).unwrap();
    let saved = saved.sanitized().unwrap();
    assert_eq!(saved.requests.len(), 2);
    assert_ne!(saved.requests[0].stable_id, saved.requests[1].stable_id);
    assert!(crate::domain::organization::valid_id(
        &saved.requests[0].stable_id
    ));
    assert_eq!(
        saved,
        serde_json::from_str::<SavedWorkspace>(&serde_json::to_string(&saved).unwrap())
            .unwrap()
            .sanitized()
            .unwrap()
    );
}

#[test]
fn corrupt_organization_is_repaired_without_dropping_requests() {
    let mut saved = workspace(vec![
        request("http://127.0.0.1/a"),
        request("http://127.0.0.1/b"),
    ]);
    for r in &mut saved.requests {
        r.stable_id = "bad".into();
        r.folder = Some("missing".into());
    }
    let saved = saved.sanitized().unwrap();
    assert_eq!(saved.requests.len(), 2);
    assert!(saved.requests.iter().all(|r| r.folder.is_none()));
    assert_ne!(saved.requests[0].stable_id, saved.requests[1].stable_id);
}
