use super::*;
use crate::domain::{Environment, Header, Resolver, Variable};

fn resolver() -> Resolver<'static> {
    Resolver::new(None).unwrap()
}
fn selected(name: &str, len: u64) -> SelectedFile {
    SelectedFile::from_metadata(std::path::PathBuf::from(name), len, None)
}
fn field(key: &str, value: &str) -> FormField {
    FormField {
        enabled: true,
        key: key.into(),
        value: value.into(),
    }
}
fn multipart_text(key: &str, value: &str) -> MultipartField {
    MultipartField {
        field: field(key, value),
        kind: PartKind::Text,
        file: None,
    }
}

#[test]
fn legacy_text_does_not_add_headers_or_change_bytes() {
    let built = BodySettings::default()
        .build("{\"n\":129.00}", &resolver())
        .unwrap();
    assert_eq!(built.inline.as_deref(), Some(b"{\"n\":129.00}".as_slice()));
    assert!(built.content_type.is_none());
    assert!(built.upload.is_none());
}

#[test]
fn switching_modes_preserves_independent_form_and_upload_drafts() {
    let mut body = BodySettings::default();
    body.form.push(field("title", "keep me"));
    body.multipart.push(multipart_text("title", "also keep me"));
    body.file = Some(selected("archive.bin", 123));
    for mode in BodyMode::ALL {
        body.set_mode(mode);
    }
    assert_eq!(body.form[0].value, "keep me");
    assert_eq!(body.multipart[0].field.value, "also keep me");
    assert!(body.file.is_some());
}

#[test]
fn none_mode_does_not_send_inactive_drafts() {
    let mut body = BodySettings::default();
    body.set_mode(BodyMode::None);
    body.form.push(field("secret", "do not send"));
    let built = body.build("old text", &resolver()).unwrap();
    assert!(built.inline.is_none() && built.upload.is_none() && built.content_type.is_none());
}

#[test]
fn typed_text_modes_supply_a_default_but_never_reformat() {
    for (mode, content_type) in [
        (BodyMode::Json, "application/json"),
        (BodyMode::Text, "text/plain; charset=utf-8"),
        (BodyMode::Xml, "application/xml"),
    ] {
        let mut body = BodySettings::default();
        body.set_mode(mode);
        let built = body
            .build(" intentionally invalid { 129.00 ", &resolver())
            .unwrap();
        assert_eq!(built.content_type.as_deref(), Some(content_type));
        assert_eq!(built.inline.unwrap(), b" intentionally invalid { 129.00 ");
    }
}

#[test]
fn forms_resolve_before_encoding_and_preserve_duplicate_keys() {
    let environment = Environment {
        name: "Local".into(),
        variables: vec![Variable {
            name: "value".into(),
            value: "a+b & café".into(),
            secret: false,
        }],
    };
    let mut body = BodySettings::default();
    body.set_mode(BodyMode::UrlEncoded);
    body.form = vec![
        field("tag", "{{value}}"),
        field("tag", ""),
        FormField {
            enabled: false,
            ..field("ignored", "{{undefined}}")
        },
        field("", ""),
    ];
    let built = body
        .build("ignored", &Resolver::new(Some(&environment)).unwrap())
        .unwrap();
    assert_eq!(
        String::from_utf8(built.inline.unwrap()).unwrap(),
        "tag=a%2Bb+%26+caf%C3%A9&tag="
    );
    assert_eq!(
        built.content_type.as_deref(),
        Some("application/x-www-form-urlencoded")
    );
}

#[test]
fn missing_form_names_are_reported_without_echoing_values() {
    let mut body = BodySettings::default();
    body.set_mode(BodyMode::UrlEncoded);
    body.form.push(field("", "private-value"));
    let error = body.build("", &resolver()).unwrap_err();
    assert!(!error.contains("private-value"));
}

#[test]
fn explicit_text_content_type_wins_but_framing_conflicts_are_refused() {
    let mut body = BodySettings::default();
    body.set_mode(BodyMode::Json);
    let built = body.build("{}", &resolver()).unwrap();
    let mut headers = vec![Header {
        name: "content-type".into(),
        value: "application/vnd.example+json".into(),
    }];
    built.apply_headers(&mut headers).unwrap();
    assert_eq!(headers.len(), 1);
    assert_eq!(headers[0].value, "application/vnd.example+json");
    headers.push(Header {
        name: "Content-Length".into(),
        value: "999".into(),
    });
    assert!(built.apply_headers(&mut headers).is_err());
}

#[test]
fn multipart_has_exact_framing_and_keeps_file_bytes_out_of_memory() {
    let mut body = BodySettings::default();
    body.set_mode(BodyMode::Multipart);
    body.multipart = vec![
        multipart_text("note", "héllo"),
        MultipartField {
            field: field("document", ""),
            kind: PartKind::File,
            file: Some(selected("report.pdf", 255 * 1024 * 1024)),
        },
    ];
    let built = body
        .build_with_boundary("", &resolver(), "acw-test")
        .unwrap();
    assert_eq!(
        built.content_type.as_deref(),
        Some("multipart/form-data; boundary=acw-test")
    );
    assert!(built.inline.is_none());
    let upload = built.upload.unwrap();
    let segments = upload.segments().unwrap();
    let inline: Vec<u8> = segments
        .iter()
        .filter_map(|s| match s {
            UploadSegment::Bytes(bytes) => Some(bytes.as_ref()),
            _ => None,
        })
        .flatten()
        .copied()
        .collect();
    assert!(
        String::from_utf8(inline.clone())
            .unwrap()
            .contains("name=\"note\"\r\n\r\nhéllo\r\n")
    );
    assert!(
        String::from_utf8(inline.clone())
            .unwrap()
            .contains("filename=\"report.pdf\"\r\nContent-Type: application/pdf\r\n\r\n")
    );
    assert!(inline.ends_with(b"\r\n--acw-test--\r\n"));
    assert_eq!(
        upload.content_length().unwrap(),
        inline.len() as u64 + 255 * 1024 * 1024
    );
    assert!(inline.len() < 1024);
}

#[test]
fn invalid_multipart_names_and_boundaries_are_rejected() {
    let mut body = BodySettings::default();
    body.set_mode(BodyMode::Multipart);
    body.multipart
        .push(multipart_text("x\r\nInjected: value", "private-value"));
    assert!(body.build("", &resolver()).is_err());
    body.multipart.clear();
    for bad in ["", "x\r\ny", "has space", "x\"y"] {
        assert!(body.build_with_boundary("", &resolver(), bad).is_err());
    }
}

#[test]
fn missing_and_disabled_attachments_never_read_or_send_files() {
    let mut body = BodySettings::default();
    body.set_mode(BodyMode::Binary);
    assert!(body.build("", &resolver()).is_err());
    body.set_mode(BodyMode::Multipart);
    body.multipart.push(MultipartField {
        field: field("document", ""),
        kind: PartKind::File,
        file: None,
    });
    assert!(body.build("", &resolver()).is_err());
    body.multipart[0].field.enabled = false;
    assert!(body.build("", &resolver()).is_ok());
}

#[test]
fn file_paths_and_selections_never_serialize() {
    let mut body = BodySettings::default();
    body.set_mode(BodyMode::Binary);
    body.file = Some(selected("private-folder/local-secret.bin", 123));
    body.multipart.push(MultipartField {
        field: field("document", ""),
        kind: PartKind::File,
        file: body.file.clone(),
    });
    let serialized = serde_json::to_string(&body).unwrap();
    assert!(!serialized.contains("private-folder") && !serialized.contains("local-secret"));
    let restored: BodySettings = serde_json::from_str(&serialized).unwrap();
    assert_eq!(restored.mode, BodyMode::Binary);
    assert!(restored.file.is_none() && restored.multipart[0].file.is_none());
    assert!(restored.build("", &resolver()).is_err());
    let debug = format!("{:?}", body.file.unwrap());
    assert!(!debug.contains("private-folder") && !debug.contains("local-secret"));
}

#[test]
fn multipart_header_boundary_must_match_generated_framing() {
    let mut body = BodySettings::default();
    body.set_mode(BodyMode::Multipart);
    let built = body
        .build_with_boundary("", &resolver(), "acw-test")
        .unwrap();
    let mut headers = vec![Header {
        name: "Content-Type".into(),
        value: "multipart/form-data; boundary=other".into(),
    }];
    assert!(built.apply_headers(&mut headers).is_err());
    headers[0].value = "multipart/form-data".into();
    built.apply_headers(&mut headers).unwrap();
    assert_eq!(headers[0].value, "multipart/form-data; boundary=acw-test");
}

#[test]
fn a_file_part_does_not_resolve_its_inactive_text_value() {
    let mut body = BodySettings::default();
    body.set_mode(BodyMode::Multipart);
    body.multipart.push(MultipartField {
        field: field("document", "{{inactive_missing_value}}"),
        kind: PartKind::File,
        file: Some(selected("file.bin", 3)),
    });
    assert!(body.build("", &resolver()).is_ok());
}

#[test]
fn framing_overflow_and_content_type_injection_are_refused() {
    let mut body = BodySettings::default();
    body.set_mode(BodyMode::Multipart);
    body.multipart.push(MultipartField {
        field: field("file", ""),
        kind: PartKind::File,
        file: Some(selected("file.bin", u64::MAX)),
    });
    let built = body.build("", &resolver()).unwrap();
    assert!(built.content_length().is_err());
    body.set_mode(BodyMode::Text);
    body.content_type = Some("text/plain\r\nInjected: hidden".into());
    assert!(body.build("hi", &resolver()).is_err());
}

#[test]
fn filenames_are_basename_only_and_header_safe() {
    let mut body = BodySettings::default();
    body.set_mode(BodyMode::Multipart);
    body.multipart.push(MultipartField {
        field: field("file", ""),
        kind: PartKind::File,
        file: Some(selected("private-directory/quo\"te\r\n.txt", 3)),
    });
    let built = body.build("", &resolver()).unwrap();
    let segments = built.upload.unwrap().segments().unwrap();
    let UploadSegment::Bytes(header) = &segments[0] else {
        panic!("part header")
    };
    let header = std::str::from_utf8(header).unwrap();
    assert!(!header.contains("private-directory"));
    assert!(header.contains("filename=\"quo%22te%0D%0A.txt\""));
}
