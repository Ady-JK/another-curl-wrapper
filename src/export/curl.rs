use crate::domain::{Method, RequestSpec};

/// Renders `spec` as a copy-pasteable `curl` command. This is text only: nothing
/// is executed, and header values are included exactly as they will be sent.
pub fn to_curl(spec: &RequestSpec) -> String {
    try_to_curl(spec).unwrap_or_else(|error| format!("# cURL export unavailable: {error}"))
}

/// Fallible form used by previews/clipboard: never approximate binary data or
/// ambiguous multipart names. Selecting/copying a request never opens files.
pub fn try_to_curl(spec: &RequestSpec) -> Result<String, String> {
    use crate::domain::body::{UploadPart, UploadSpec};
    let multipart = matches!(spec.upload, Some(UploadSpec::Multipart { .. }));
    let mut parts = vec!["curl".to_owned()];
    if spec
        .headers
        .iter()
        .any(|h| h.name.eq_ignore_ascii_case("accept-encoding"))
    {
        parts.push("--compressed".into());
    }

    let body = spec
        .body
        .as_deref()
        .filter(|body| !body.is_empty())
        .map(std::str::from_utf8)
        .transpose()
        .map_err(|_| "Binary bytes cannot be exported inline. Select the body as a file.")?;
    if body.is_some_and(|text| text.contains('\0')) {
        return Err("NUL bytes cannot be represented in an inline command.".into());
    }

    if !spec.verify_tls {
        parts.push("-k".to_owned());
    }
    if spec.method == Method::Head {
        parts.push("--head".to_owned());
    } else if spec.method != Method::Get || body.is_some() || spec.upload.is_some() {
        parts.push(format!("-X {}", spec.method));
    }
    parts.push(quote(spec.url.as_str()));

    for header in &spec.headers {
        if multipart
            && (header.name.eq_ignore_ascii_case("content-type")
                || header.name.eq_ignore_ascii_case("content-length"))
        {
            continue;
        }
        parts.push(format!(
            "-H {}",
            quote(&format!("{}: {}", header.name, header.value))
        ));
    }
    if let Some(body) = body {
        parts.push(format!("--data-raw {}", quote(&body)));
    }

    if let Some(upload) = &spec.upload {
        upload.segments()?;
        match upload {
            UploadSpec::Binary(file) => parts.push(format!(
                "--data-binary {}",
                quote(&format!(
                    "@{}",
                    file.path()
                        .to_str()
                        .ok_or("The file path is not Unicode.")?
                ))
            )),
            UploadSpec::Multipart { parts: fields, .. } if !fields.is_empty() => {
                for field in fields {
                    let name = match field {
                        UploadPart::Text { name, .. } | UploadPart::File { name, .. } => name,
                    };
                    if name.contains(['=', '\0']) {
                        return Err("This multipart field name cannot be represented accurately in cURL form syntax.".into());
                    }
                    match field {
                        UploadPart::Text { value, .. } => {
                            if value.contains('\0') {
                                return Err(
                                    "NUL bytes cannot be represented in a cURL form argument."
                                        .into(),
                                );
                            }
                            parts.push(format!(
                                "--form-string {}",
                                quote(&format!("{name}={value}"))
                            ));
                        }
                        UploadPart::File { file, .. } => {
                            let path = file
                                .path()
                                .to_str()
                                .ok_or("The file path is not Unicode.")?
                                .replace('\\', "\\\\")
                                .replace('"', "\\\"");
                            parts.push(format!("--form {}", quote(&format!("{name}=@\"{path}\""))));
                        }
                    }
                }
            }
            UploadSpec::Multipart { boundary, .. } => {
                parts.push(format!(
                    "-H {}",
                    quote(&format!(
                        "Content-Type: multipart/form-data; boundary={boundary}"
                    ))
                ));
                parts.push(format!(
                    "--data-raw {}",
                    quote(&format!("--{boundary}--\r\n"))
                ));
            }
        }
    }
    Ok(parts.join(" \\\n  "))
}

/// Wraps `text` in single quotes, escaping embedded single quotes for POSIX shells.
fn quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

#[cfg(test)]
mod tests {
    use url::Url;

    use super::*;
    use crate::domain::Header;

    fn spec(method: Method, url: &str) -> RequestSpec {
        let mut spec = RequestSpec::get(Url::parse(url).expect("valid URL"));
        spec.method = method;
        spec
    }

    #[test]
    fn plain_get_is_just_the_url() {
        assert_eq!(
            to_curl(&spec(Method::Get, "http://127.0.0.1:8080/ok")),
            "curl \\\n  'http://127.0.0.1:8080/ok'"
        );
    }

    #[test]
    fn headers_become_h_flags() {
        let mut request = spec(Method::Get, "http://h/");
        request.headers.push(Header {
            name: "Accept".to_owned(),
            value: "application/json".to_owned(),
        });
        assert_eq!(
            to_curl(&request),
            "curl \\\n  'http://h/' \\\n  -H 'Accept: application/json'"
        );
    }

    #[test]
    fn post_with_body_names_the_method_and_data() {
        let mut request = spec(Method::Post, "http://h/orders");
        request.body = Some(br#"{"id":1}"#.to_vec());
        assert_eq!(
            to_curl(&request),
            "curl \\\n  -X POST \\\n  'http://h/orders' \\\n  --data-raw '{\"id\":1}'"
        );
    }

    #[test]
    fn non_get_without_body_still_names_the_method() {
        assert_eq!(
            to_curl(&spec(Method::Delete, "http://h/x")),
            "curl \\\n  -X DELETE \\\n  'http://h/x'"
        );
    }

    #[test]
    fn get_with_a_body_names_the_method() {
        let mut request = spec(Method::Get, "http://h/x");
        request.body = Some(b"q".to_vec());
        assert!(to_curl(&request).contains("-X GET"));
    }

    #[test]
    fn single_quotes_are_escaped_for_the_shell() {
        let mut request = spec(Method::Post, "http://h/");
        request.body = Some(b"it's".to_vec());
        assert!(to_curl(&request).ends_with(r"--data-raw 'it'\''s'"));
    }

    #[test]
    fn head_uses_the_head_flag_and_insecure_requests_use_k() {
        assert_eq!(
            to_curl(&spec(Method::Head, "http://h/x")),
            "curl \\\n  --head \\\n  'http://h/x'"
        );
        let mut request = spec(Method::Get, "https://h/");
        request.verify_tls = false;
        assert_eq!(to_curl(&request), "curl \\\n  -k \\\n  'https://h/'");
    }

    #[test]
    fn empty_body_is_not_sent_as_data() {
        let mut request = spec(Method::Post, "http://h/");
        request.body = Some(Vec::new());
        assert!(!to_curl(&request).contains("--data-raw"));
    }
}

#[cfg(test)]
mod upload_tests {
    use super::*;
    use crate::domain::body::{SelectedFile, UploadPart, UploadSpec};
    fn file() -> SelectedFile {
        SelectedFile::from_metadata("/synthetic/quo\"te;file.bin".into(), 123, None)
    }
    #[test]
    fn file_export_is_text_only_and_quotes_curl_file_syntax() {
        let mut spec = RequestSpec::get("http://127.0.0.1/upload".parse().unwrap());
        spec.method = Method::Post;
        spec.upload = Some(UploadSpec::Binary(file()));
        let curl = try_to_curl(&spec).unwrap();
        assert!(curl.contains("--data-binary '@/synthetic/quo\"te;file.bin'"));
        spec.upload = Some(UploadSpec::Multipart {
            boundary: "acw-test".into(),
            parts: vec![
                UploadPart::Text {
                    name: "note".into(),
                    value: "@literal;type=text/plain".into(),
                },
                UploadPart::File {
                    name: "file".into(),
                    file: file(),
                },
            ],
        });
        spec.headers = vec![
            crate::domain::Header {
                name: "Content-Type".into(),
                value: "multipart/form-data; boundary=acw-test".into(),
            },
            crate::domain::Header {
                name: "Content-Length".into(),
                value: "123".into(),
            },
        ];
        let curl = try_to_curl(&spec).unwrap();
        assert!(curl.contains("--form-string 'note=@literal;type=text/plain'"));
        assert!(curl.contains("--form 'file=@\"/synthetic/quo\\\"te;file.bin\"'"));
        assert!(!curl.contains("boundary=") && !curl.contains("Content-Length"));
    }
    #[test]
    fn ambiguous_inline_binary_and_form_names_are_not_exported_lossily() {
        let mut spec = RequestSpec::get("http://127.0.0.1/upload".parse().unwrap());
        spec.body = Some(vec![0xff, 0]);
        assert!(try_to_curl(&spec).is_err());
        spec.body = None;
        spec.upload = Some(UploadSpec::Multipart {
            boundary: "acw-test".into(),
            parts: vec![UploadPart::Text {
                name: "a=b".into(),
                value: "private".into(),
            }],
        });
        assert!(try_to_curl(&spec).is_err());
    }
}
