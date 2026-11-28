//! Environment → request → local transport, and persistence across a restart.
use acw::backend::{HttpBackend, HyperBackend};
use acw::domain::{
    Auth, DEFAULT_TIMEOUT, Environment, Header, Method, RequestTemplate, RunOutcome, Variable,
};
use acw::persist::{FORMAT_VERSION, Loaded, SavedAuth, SavedRequest, SavedWorkspace, Store};

fn environment(base: String, source: &str) -> Environment {
    Environment {
        name: source.into(),
        variables: vec![
            Variable {
                name: "base_url".into(),
                value: base,
                secret: false,
            },
            Variable {
                name: "source".into(),
                value: source.into(),
                secret: false,
            },
            Variable {
                name: "access_token".into(),
                value: "fixture-environment-secret".into(),
                secret: true,
            },
        ],
    }
}

fn request(environment: &Environment) -> Result<acw::domain::RequestSpec, String> {
    RequestTemplate {
        method: Method::Post,
        url: "{{base_url}}/echo?source={{source}}",
        headers: vec![Header {
            name: "X-Source".into(),
            value: "{{source}}".into(),
        }],
        body: Some("{\"source\":\"{{source}}\"}"),
        auth: Auth::Bearer {
            token: "{{access_token}}".into(),
        },
        verify_tls: true,
        timeout: DEFAULT_TIMEOUT,
        response_body_limit: acw::domain::DEFAULT_RESPONSE_BODY_LIMIT,
    }
    .resolve(Some(environment))
}

#[tokio::test]
async fn switching_environments_changes_actual_loopback_target_headers_body_and_auth() {
    let backend = HyperBackend::new(tokio::runtime::Handle::current());
    for source in ["local", "staging-fixture"] {
        let addr = acw_test_server::spawn_ephemeral().expect("loopback server");
        let environment = environment(format!("http://{addr}"), source);
        let run = backend.execute(request(&environment).unwrap()).await;
        let RunOutcome::Completed(response) = run.outcome else {
            panic!("local request failed")
        };
        let echoed: serde_json::Value = serde_json::from_slice(&response.body).unwrap();
        assert_eq!(response.status, 200);
        assert_eq!(echoed["query"], format!("source={source}"));
        assert_eq!(echoed["headers"]["x-source"], source);
        assert_eq!(
            echoed["headers"]["authorization"],
            "Bearer fixture-environment-secret"
        );
        assert_eq!(echoed["body"], format!("{{\"source\":\"{source}\"}}"));
    }
}

#[test]
fn real_store_restores_templates_and_definitions_but_requires_secrets_again() {
    let dir = std::env::temp_dir().join(format!("acw-env-test-{}", std::process::id()));
    let path = dir.join("workspace.json");
    let store = Store::new(path.clone());
    let saved = SavedWorkspace {
        shared_auth: Default::default(),
        view_preferences: Default::default(),
        folders: Vec::new(),
        version: FORMAT_VERSION,
        requests: vec![SavedRequest {
            body_settings: None,
            auth_inherit: false,
            stable_id: String::new(),
            name: String::new(),
            folder: None,
            method: "POST".into(),
            url: "{{base_url}}/echo?source={{source}}".into(),
            headers: Vec::new(),
            body: "{\"source\":\"{{source}}\"}".into(),
            verify_tls: true,
            follow_redirects: false,
            timeout: "30".into(),
            response_limit_mib: "7".into(),
            auth: SavedAuth {
                kind: "bearer".into(),
                token_variable: Some("access_token".into()),
                ..SavedAuth::default()
            },
        }],
        open_tabs: vec![0],
        active: 0,
        request_height: 300.,
        show_compare: true,
        vim: false,
        environments: vec![environment("http://127.0.0.1:8080".into(), "local")],
        active_environment: Some(0),
    };
    store.save(&saved).unwrap();
    assert!(
        !std::fs::read_to_string(&path)
            .unwrap()
            .contains("fixture-environment-secret")
    );
    let Loaded::Workspace(loaded) = store.load() else {
        panic!("saved workspace must load")
    };
    assert_eq!(loaded.active_environment, Some(0));
    assert_eq!(loaded.requests[0].url, saved.requests[0].url);
    assert_eq!(loaded.requests[0].response_limit_mib, "7");
    assert_eq!(
        loaded.requests[0].auth.token_variable.as_deref(),
        Some("access_token")
    );
    assert!(loaded.environments[0].variables[2].value.is_empty());
    assert!(request(&loaded.environments[0]).is_err());
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(dir).unwrap();
}
