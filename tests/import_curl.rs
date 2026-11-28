//! Import-to-transport verification. No shell execution or external hosts.
use acw::backend::{HttpBackend, HyperBackend};
use acw::domain::RunOutcome;
use acw::import::from_curl;
use acw::persist::{SavedAuth, SavedRequest, SavedRow, SavedWorkspace, Store};

#[tokio::test]
async fn imported_json_request_reaches_loopback_with_auth_and_literal_body() {
    let addr = acw_test_server::spawn_ephemeral().expect("local server");
    let imported = from_curl(&format!("curl 'http://{addr}/echo' --json '{{\"name\":\"it'\\''s $literal\"}}' -H 'X-Test: imported' -u demo:fixture" )).expect("import");
    let run = HyperBackend::new(tokio::runtime::Handle::current())
        .execute(imported.request)
        .await;
    let RunOutcome::Completed(response) = run.outcome else {
        panic!("local request did not complete")
    };
    assert_eq!(response.status, 200);
    let echo: serde_json::Value = serde_json::from_slice(&response.body).expect("JSON echo");
    assert_eq!(echo["method"], "POST");
    assert_eq!(echo["body"], r#"{"name":"it's $literal"}"#);
    assert_eq!(echo["headers"]["content-type"], "application/json");
    assert_eq!(echo["headers"]["authorization"], "Basic ZGVtbzpmaXh0dXJl");
    assert_eq!(echo["headers"]["x-test"], "imported");
}

#[tokio::test]
async fn imported_query_and_explicit_get_body_survive_transport() {
    let addr = acw_test_server::spawn_ephemeral().expect("local server");
    let backend = HyperBackend::new(tokio::runtime::Handle::current());
    for (args, expected_query, expected_body) in [
        ("-G -d second=2", "first=1&second=2", ""),
        ("-X GET --data-raw literal", "first=1", "literal"),
    ] {
        let imported =
            from_curl(&format!("curl 'http://{addr}/echo?first=1' {args}")).expect("import");
        let run = backend.execute(imported.request).await;
        let RunOutcome::Completed(response) = run.outcome else {
            panic!("local request did not complete")
        };
        let echo: serde_json::Value = serde_json::from_slice(&response.body).expect("JSON echo");
        assert_eq!(echo["method"], "GET");
        assert_eq!(echo["query"], expected_query);
        assert_eq!(echo["body"], expected_body);
    }
}

#[test]
fn imported_credentials_are_redacted_by_the_real_workspace_store() {
    let imported = from_curl("curl 'http://127.0.0.1/echo?token=fixture-query' -u demo:fixture-pass -b 'session=fixture-cookie' --json '{\"password\":\"fixture-body\"}'").expect("import");
    let spec = imported.request;
    let workspace = SavedWorkspace {
        shared_auth: Default::default(),
        view_preferences: Default::default(),
        folders: Vec::new(),
        version: 1,
        requests: vec![SavedRequest {
            body_settings: None,
            auth_inherit: false,
            stable_id: String::new(),
            name: String::new(),
            folder: None,
            method: spec.method.to_string(),
            url: spec.url.to_string(),
            headers: spec
                .headers
                .into_iter()
                .map(|h| SavedRow {
                    enabled: true,
                    key: h.name,
                    value: h.value,
                })
                .collect(),
            body: String::from_utf8(spec.body.unwrap()).unwrap(),
            verify_tls: spec.verify_tls,
            follow_redirects: imported.follow_redirects,
            timeout: "30".into(),
            response_limit_mib: "256".into(),
            auth: SavedAuth::default(),
        }],
        open_tabs: vec![0],
        active: 0,
        request_height: 300.,
        show_compare: true,
        vim: false,
        environments: Vec::new(),
        active_environment: None,
    };
    let dir = std::env::temp_dir().join(format!("acw-import-test-{}", std::process::id()));
    let path = dir.join("workspace.json");
    Store::new(path.clone()).save(&workspace).expect("save");
    let saved = std::fs::read_to_string(&path).expect("read own fixture");
    for secret in [
        "fixture-query",
        "fixture-pass",
        "fixture-cookie",
        "fixture-body",
        "ZGVtbzpmaXh0dXJlLXBhc3M=",
    ] {
        assert!(
            !saved.contains(secret),
            "saved file contains fixture secret"
        );
    }
    std::fs::remove_file(path).expect("remove own fixture");
    std::fs::remove_dir(dir).expect("remove own fixture directory");
}
