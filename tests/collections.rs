//! Portable files → import → environment resolution → real loopback transport.
use acw::{
    backend::{HttpBackend, HyperBackend},
    collections::{Collection, export_directory, import_directory},
    domain::{
        Auth, DEFAULT_RESPONSE_BODY_LIMIT, DEFAULT_TIMEOUT, Header, Method, RequestTemplate,
        RunOutcome, organization::new_id,
    },
    persist::SavedRequest,
};
#[tokio::test]
async fn exported_collection_restores_a_usable_templated_request_without_exporting_secrets() {
    let addr = acw_test_server::spawn_ephemeral().unwrap();
    let request:SavedRequest=serde_json::from_value(serde_json::json!({
        "stable_id":new_id(),"name":"Echo","method":"POST","url":"{{base_url}}/echo?source=portable",
        "headers":[{"enabled":true,"key":"X-Source","value":"{{source}}"}],"body":"{\"source\":\"{{source}}\"}",
        "auth":{"kind":"bearer","username":"","key_name":"","key_placement":"header","token_variable":"access_token"}
    })).unwrap();
    let collection = Collection {
        name: "Local".into(),
        folders: vec![],
        requests: vec![request],
        environments: vec![
            serde_json::from_value(serde_json::json!({"name":"Local","variables":[
                {"name":"base_url","value":format!("http://{addr}"),"secret":false},
                {"name":"source","value":"portable","secret":false},
                {"name":"access_token","value":"fixture-export-secret","secret":true}
            ]}))
            .unwrap(),
        ],
        active_environment: Some(0),
    };
    let root = std::env::temp_dir().join(format!("acw-collection-e2e-{}", new_id()));
    export_directory(&root, &collection).unwrap();
    let mut restored = import_directory(&root).unwrap();
    assert_eq!(
        restored.requests[0].stable_id,
        collection.requests[0].stable_id
    );
    let build = |c: &Collection| {
        let r = &c.requests[0];
        RequestTemplate {
            method: Method::Post,
            url: &r.url,
            headers: r
                .headers
                .iter()
                .map(|h| Header {
                    name: h.key.clone(),
                    value: h.value.clone(),
                })
                .collect(),
            body: Some(&r.body),
            auth: Auth::Bearer {
                token: "{{access_token}}".into(),
            },
            verify_tls: true,
            timeout: DEFAULT_TIMEOUT,
            response_body_limit: DEFAULT_RESPONSE_BODY_LIMIT,
        }
        .resolve(Some(&c.environments[0]))
    };
    assert!(build(&restored).is_err(), "secret must be supplied again");
    restored.environments[0].variables[2].value = "fixture-runtime-secret".into();
    let backend = HyperBackend::new(tokio::runtime::Handle::current());
    let run = backend.execute(build(&restored).unwrap()).await;
    let RunOutcome::Completed(response) = run.outcome else {
        panic!("loopback request failed")
    };
    assert_eq!(response.status, 200);
    let echo: serde_json::Value = serde_json::from_slice(&response.body).unwrap();
    assert_eq!(echo["headers"]["x-source"], "portable");
    assert_eq!(
        echo["headers"]["authorization"],
        "Bearer fixture-runtime-secret"
    );
    assert_eq!(echo["body"], "{\"source\":\"portable\"}");
    std::fs::remove_dir_all(root).unwrap();
}
