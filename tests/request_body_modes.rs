//! Body authoring reaches the existing transport without conversion or auto-send.
use acw::{
    backend::{HttpBackend, HyperBackend},
    domain::{
        Environment, Method, RequestSpec, Resolver, RunOutcome, Variable,
        body::{BodyMode, BodySettings, FormField},
    },
};

#[tokio::test]
async fn encoded_form_reaches_loopback_with_duplicate_keys_and_literal_unicode() {
    let addr = acw_test_server::spawn_ephemeral().unwrap();
    let mut request = RequestSpec::get(format!("http://{addr}/echo").parse().unwrap());
    request.method = Method::Post;
    let env = Environment {
        name: "Local".into(),
        variables: vec![Variable {
            name: "value".into(),
            value: "a+b & café".into(),
            secret: false,
        }],
    };
    let mut settings = BodySettings::default();
    settings.set_mode(BodyMode::UrlEncoded);
    settings.form = vec![
        FormField {
            enabled: true,
            key: "tag".into(),
            value: "{{value}}".into(),
        },
        FormField {
            enabled: true,
            key: "tag".into(),
            value: String::new(),
        },
    ];
    let built = settings
        .build("unused", &Resolver::new(Some(&env)).unwrap())
        .unwrap();
    built.apply_headers(&mut request.headers).unwrap();
    request.body = built.inline;
    let run = HyperBackend::new(tokio::runtime::Handle::current())
        .execute(request)
        .await;
    let RunOutcome::Completed(response) = run.outcome else {
        panic!("loopback form failed")
    };
    let echo: serde_json::Value = serde_json::from_slice(&response.body).unwrap();
    assert_eq!(
        echo["headers"]["content-type"],
        "application/x-www-form-urlencoded"
    );
    assert_eq!(echo["body"], "tag=a%2Bb+%26+caf%C3%A9&tag=");
}

#[tokio::test]
async fn deliberately_invalid_json_is_sent_verbatim_when_the_user_sends() {
    let addr = acw_test_server::spawn_ephemeral().unwrap();
    let mut request = RequestSpec::get(format!("http://{addr}/echo").parse().unwrap());
    request.method = Method::Post;
    let mut settings = BodySettings::default();
    settings.set_mode(BodyMode::Json);
    let source = "{\n  \"number\": 129.00, broken\n}";
    let built = settings
        .build(source, &Resolver::new(None).unwrap())
        .unwrap();
    built.apply_headers(&mut request.headers).unwrap();
    request.body = built.inline;
    let run = HyperBackend::new(tokio::runtime::Handle::current())
        .execute(request)
        .await;
    let RunOutcome::Completed(response) = run.outcome else {
        panic!("loopback JSON failed")
    };
    let echo: serde_json::Value = serde_json::from_slice(&response.body).unwrap();
    assert_eq!(echo["headers"]["content-type"], "application/json");
    assert_eq!(echo["body"], source);
}
