use super::*;
use crate::domain::body::{
    BodyMode, BodySettings, FormField, MultipartField, PartKind, SelectedFile,
};
fn request() -> SavedRequest {
    serde_json::from_value(
        serde_json::json!({"method":"POST","url":"http://127.0.0.1/upload","headers":[],"body":""}),
    )
    .unwrap()
}
#[test]
fn body_settings_redact_all_inactive_modes_and_keep_safe_references() {
    let mut body = BodySettings::default();
    body.set_mode(BodyMode::None);
    body.form = vec![
        FormField {
            enabled: false,
            key: "token".into(),
            value: "private-form-token".into(),
        },
        FormField {
            enabled: true,
            key: "password".into(),
            value: "{{password}}".into(),
        },
        FormField {
            enabled: true,
            key: "{{header_name}}".into(),
            value: "private-dynamic-value".into(),
        },
    ];
    body.multipart = vec![MultipartField {
        field: FormField {
            enabled: false,
            key: "api_key".into(),
            value: "private-multipart-key".into(),
        },
        kind: PartKind::File,
        file: Some(SelectedFile::from_metadata(
            "/synthetic/private-upload.bin".into(),
            123,
            None,
        )),
    }];
    body.file = body.multipart[0].file.clone();
    let mut r = request();
    r.body_settings = Some(body);
    let mut w:SavedWorkspace=serde_json::from_value(serde_json::json!({"version":8,"requests":[],"open_tabs":[],"active":0,"request_height":300,"show_compare":true})).unwrap();
    w.requests.push(r);
    let safe = w.redacted();
    let encoded = serde_json::to_string(&safe).unwrap();
    for private in [
        "private-form-token",
        "private-dynamic-value",
        "private-multipart-key",
        "private-upload",
    ] {
        assert!(!encoded.contains(private));
    }
    let body = safe.requests[0].body_settings.as_ref().unwrap();
    assert_eq!(body.form[1].value, "{{password}}");
    assert!(body.file.is_none() && body.multipart[0].file.is_none());
}
#[test]
fn old_requests_keep_legacy_body_defaults() {
    assert!(request().body_settings.is_none());
}
#[test]
fn xml_redaction_handles_attributes_nested_elements_and_whole_references() {
    let input = "<root password='private-a'><token><![CDATA[private-b]]></token><keep n='129.00'>  exact  </keep><x:secret xmlns:x='urn:local'><nested>private-c</nested></x:secret><api_key>{{token}}</api_key></root>";
    let safe = redact_body(input);
    for private in ["private-a", "private-b", "private-c"] {
        assert!(!safe.contains(private));
    }
    assert!(safe.contains("<keep n='129.00'>  exact  </keep>"));
    assert!(safe.contains("<api_key>{{token}}</api_key>"));
}
#[test]
fn unsafe_or_unfinished_xml_is_kept_in_memory_only() {
    assert_eq!(
        super::body::redact_typed_body("<root><password>private</root>", Some(BodyMode::Xml)),
        ""
    );
    assert_eq!(
        super::body::redact_typed_body(
            "<!DOCTYPE x [<!ENTITY v 'private'>]><x>&v;</x>",
            Some(BodyMode::Xml)
        ),
        ""
    );
}

#[test]
fn xml_attribute_redaction_does_not_trust_compressed_position_lengths() {
    let input = format!(
        "<root password{}={}\"private-value\"><keep>ok</keep></root>",
        " ".repeat(300),
        " ".repeat(300)
    );
    let safe = redact_body(&input);
    assert!(!safe.contains("private-value"));
    assert!(safe.contains("<keep>ok</keep>"));
}

#[test]
fn inactive_typed_json_drafts_do_not_persist_unredactable_partial_secrets() {
    let mut body = BodySettings::default();
    body.set_mode(BodyMode::Json);
    body.set_mode(BodyMode::Binary);
    assert_eq!(body.text_mode, BodyMode::Json);
    assert_eq!(
        super::body::redact_typed_body("{\"password\": \"unfinished-private", Some(body.text_mode)),
        ""
    );
}

#[test]
fn active_structured_mode_controls_redaction_even_with_legacy_text_metadata() {
    let mut req = request();
    req.body = r#"{"password":"unfinished-private"#.into();
    req.body_settings = Some(BodySettings {
        mode: BodyMode::Json,
        text_mode: BodyMode::Text,
        ..Default::default()
    });
    let redact = |r: SavedRequest| {
        let mut w:SavedWorkspace=serde_json::from_value(serde_json::json!({"version":8,"requests":[],"open_tabs":[],"active":0,"request_height":300,"show_compare":true})).unwrap();
        w.requests.push(r);
        w.redacted().requests.remove(0)
    };
    assert!(redact(req.clone()).body.is_empty());
    req.body = "<password>unfinished-private".into();
    req.body_settings.as_mut().unwrap().mode = BodyMode::Xml;
    assert!(redact(req).body.is_empty());
}
