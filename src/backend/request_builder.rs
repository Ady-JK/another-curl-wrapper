//! Request target/header framing, independent of connection lifecycle.
use super::{pool::Sender, request_body::RequestBody};
use crate::domain::{Method, RequestSpec};
use hyper::{Method as HyperMethod, Request, header::HOST};
pub(super) fn build_request(
    spec: &RequestSpec,
    sender: &Sender,
    absolute_form: bool,
    body: RequestBody,
) -> Result<Request<RequestBody>, String> {
    let http2 = matches!(sender, Sender::Http2(_));
    // HTTP/2 and requests to a proxy carry the full URL; HTTP/1 normally sends the path.
    let uri = if http2 || absolute_form {
        spec.url.as_str().to_owned()
    } else {
        origin_form(&spec.url)
    };

    let mut builder = Request::builder()
        .method(hyper_method(spec.method))
        .uri(uri);
    let mut headers = spec.headers.clone();
    if let Some(upload) = &spec.upload {
        let content_type = match upload {
            crate::domain::body::UploadSpec::Binary(_) => "application/octet-stream".into(),
            crate::domain::body::UploadSpec::Multipart { boundary, .. } => {
                format!("multipart/form-data; boundary={boundary}")
            }
        };
        crate::domain::body::BuiltBody {
            inline: None,
            upload: Some(upload.clone()),
            content_type: Some(content_type),
        }
        .apply_headers(&mut headers)?;
    }
    for header in &headers {
        builder = builder.header(header.name.as_str(), header.value.as_str());
    }
    let has_host = spec
        .headers
        .iter()
        .any(|header| header.name.eq_ignore_ascii_case("host"));
    if !http2 && !has_host {
        builder = builder.header(HOST, authority(&spec.url));
    }

    builder.body(body).map_err(|error| error.to_string())
}

/// `/path?query`, as HTTP/1 requests send it.
fn origin_form(url: &url::Url) -> String {
    match url.query() {
        Some(query) => format!("{}?{query}", url.path()),
        None => url.path().to_owned(),
    }
}

/// `host` or `host:port` (port only when it is not the scheme's default).
fn authority(url: &url::Url) -> String {
    let host = url.host_str().unwrap_or_default();
    match url.port() {
        Some(port) => format!("{host}:{port}"),
        None => host.to_owned(),
    }
}

fn hyper_method(method: Method) -> HyperMethod {
    match method {
        Method::Get => HyperMethod::GET,
        Method::Post => HyperMethod::POST,
        Method::Put => HyperMethod::PUT,
        Method::Patch => HyperMethod::PATCH,
        Method::Delete => HyperMethod::DELETE,
        Method::Head => HyperMethod::HEAD,
        Method::Options => HyperMethod::OPTIONS,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(text: &str) -> url::Url {
        url::Url::parse(text).expect("valid URL")
    }

    #[test]
    fn origin_form_keeps_path_and_query_only() {
        assert_eq!(
            origin_form(&url("http://h/a/b?x=1&y=2#frag")),
            "/a/b?x=1&y=2"
        );
        assert_eq!(origin_form(&url("http://h")), "/");
    }

    #[test]
    fn authority_omits_default_ports_only() {
        assert_eq!(authority(&url("http://h/")), "h");
        assert_eq!(authority(&url("https://h:443/")), "h");
        assert_eq!(authority(&url("http://h:8080/")), "h:8080");
        assert_eq!(authority(&url("http://[::1]:9000/")), "[::1]:9000");
    }
}
