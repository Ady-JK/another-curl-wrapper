mod common;
use acw::{
    backend::{HttpBackend, UploadProgress, inspect_upload_file},
    domain::{
        Method, Resolver, RunOutcome,
        body::{BodyMode, BodySettings, FormField, MultipartField, PartKind},
    },
};
use std::{io::Write, path::PathBuf, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

struct Fixture(PathBuf);
impl Fixture {
    fn bytes(data: &[u8]) -> Self {
        let file = Self::sparse(data.len() as u64);
        std::fs::File::create(&file.0)
            .unwrap()
            .write_all(data)
            .unwrap();
        file
    }
    fn sparse(size: u64) -> Self {
        let p = std::env::temp_dir().join(format!("acw-upload-{}.bin", uuid::Uuid::new_v4()));
        std::fs::File::create(&p).unwrap().set_len(size).unwrap();
        Self(p)
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}
async fn sink() -> (String, tokio::task::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let task = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut head = Vec::new();
        loop {
            let b = socket.read_u8().await.unwrap();
            head.push(b);
            if head.ends_with(b"\r\n\r\n") {
                break;
            }
            assert!(head.len() < 65536);
        }
        let head = String::from_utf8(head).unwrap();
        let header = |name: &str| {
            head.lines()
                .filter_map(|l| l.split_once(':'))
                .find(|(k, _)| k.eq_ignore_ascii_case(name))
                .map(|(_, v)| v.trim().to_owned())
        };
        let length = header("content-length").unwrap().parse::<u64>().unwrap();
        let mut remaining = length;
        let mut sum = 0u64;
        let mut prefix = Vec::new();
        let mut block = vec![0; 65536];
        while remaining > 0 {
            let want = remaining.min(block.len() as u64) as usize;
            let n = socket.read(&mut block[..want]).await.unwrap();
            assert!(n > 0);
            remaining -= n as u64;
            sum += block[..n].iter().map(|b| *b as u64).sum::<u64>();
            let keep = (4096 - prefix.len()).min(n);
            prefix.extend_from_slice(&block[..keep]);
        }
        let payload=serde_json::to_vec(&serde_json::json!({"length":length,"sum":sum,"prefix":prefix,"content_type":header("content-type")})).unwrap();
        socket.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n",payload.len()).as_bytes()).await.unwrap();
        socket.write_all(&payload).await.unwrap();
    });
    (format!("http://{addr}/upload"), task)
}
fn binary(url: &str, file: acw::domain::body::SelectedFile) -> acw::domain::RequestSpec {
    let mut request = common::spec(url);
    request.method = Method::Post;
    let mut settings = BodySettings::default();
    settings.set_mode(BodyMode::Binary);
    settings.file = Some(file);
    let built = settings.build("", &Resolver::new(None).unwrap()).unwrap();
    built.apply_headers(&mut request.headers).unwrap();
    request.upload = built.upload;
    request
}
async fn send_file(size: usize) -> (serde_json::Value, UploadProgress) {
    let file = Fixture::sparse(size as u64);
    let selected = inspect_upload_file(file.0.clone()).await.unwrap();
    let (url, server) = sink().await;
    let progress = UploadProgress::default();
    let run = common::backend()
        .execute_with_upload_progress(binary(&url, selected), progress.clone())
        .await;
    let echo = serde_json::from_slice(&common::response(&run).body).unwrap();
    server.await.unwrap();
    (echo, progress)
}

#[tokio::test]
async fn binary_upload_is_exact_and_each_file_read_is_bounded() {
    let data: Vec<u8> = (0..131123).map(|i| (i % 256) as u8).collect();
    let file = Fixture::bytes(&data);
    let (url, server) = sink().await;
    let progress = UploadProgress::default();
    let selected = inspect_upload_file(file.0.clone()).await.unwrap();
    let run = common::backend()
        .execute_with_upload_progress(binary(&url, selected), progress.clone())
        .await;
    let echo: serde_json::Value = serde_json::from_slice(&common::response(&run).body).unwrap();
    server.await.unwrap();
    assert_eq!(echo["length"], data.len());
    assert_eq!(echo["sum"], data.iter().map(|b| *b as u64).sum::<u64>());
    assert_eq!(progress.snapshot().read, data.len() as u64);
    assert!(progress.snapshot().largest_read <= 65536);
    assert!(run.request.body.is_none());
    assert!(!progress.snapshot().cancelled);
}

#[tokio::test]
async fn multipart_stream_contains_literal_fields_and_the_selected_file() {
    let file = Fixture::bytes(b"file-bytes\0\xff");
    let (url, server) = sink().await;
    let mut body = BodySettings::default();
    body.set_mode(BodyMode::Multipart);
    body.multipart = vec![
        MultipartField {
            field: FormField {
                enabled: true,
                key: "note".into(),
                value: "@not-a-file;type=text/plain".into(),
            },
            kind: PartKind::Text,
            file: None,
        },
        MultipartField {
            field: FormField {
                enabled: true,
                key: "document".into(),
                value: String::new(),
            },
            kind: PartKind::File,
            file: Some(inspect_upload_file(file.0.clone()).await.unwrap()),
        },
    ];
    let built = body.build("", &Resolver::new(None).unwrap()).unwrap();
    let expected_len = built.content_length().unwrap();
    let mut request = common::spec(&url);
    request.method = Method::Post;
    built.apply_headers(&mut request.headers).unwrap();
    request.upload = built.upload;
    let run = common::backend().execute(request).await;
    let echo: serde_json::Value = serde_json::from_slice(&common::response(&run).body).unwrap();
    server.await.unwrap();
    assert_eq!(echo["length"], expected_len);
    let bytes: Vec<u8> = serde_json::from_value(echo["prefix"].clone()).unwrap();
    assert!(
        bytes
            .windows(b"@not-a-file;type=text/plain".len())
            .any(|s| s == b"@not-a-file;type=text/plain")
    );
    assert!(bytes.windows(12).any(|s| s == b"file-bytes\0\xff"));
    assert!(!String::from_utf8_lossy(&bytes).contains(file.0.parent().unwrap().to_str().unwrap()));
}

#[tokio::test]
async fn changed_or_missing_files_fail_before_connecting_and_errors_hide_paths() {
    let file = Fixture::bytes(b"old");
    let selected = inspect_upload_file(file.0.clone()).await.unwrap();
    std::fs::write(&file.0, b"changed").unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/", listener.local_addr().unwrap());
    let run = common::backend()
        .execute(binary(&url, selected.clone()))
        .await;
    assert!(matches!(run.outcome, RunOutcome::Failed(_)));
    assert!(!format!("{:?}", run.outcome).contains(file.0.to_str().unwrap()));
    assert!(
        tokio::time::timeout(Duration::from_millis(60), listener.accept())
            .await
            .is_err()
    );
    std::fs::remove_file(&file.0).unwrap();
    let run = common::backend().execute(binary(&url, selected)).await;
    assert!(matches!(run.outcome, RunOutcome::Failed(_)));
}

#[tokio::test]
async fn cancellation_stops_file_reads_under_backpressure() {
    let file = Fixture::sparse(64 * 1024 * 1024);
    let selected = inspect_upload_file(file.0.clone()).await.unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/", listener.local_addr().unwrap());
    let server = tokio::spawn(async move {
        let (_socket, _) = listener.accept().await.unwrap();
        tokio::time::sleep(Duration::from_secs(2)).await;
    });
    let progress = UploadProgress::default();
    let backend = common::backend();
    let result = tokio::time::timeout(
        Duration::from_millis(120),
        backend.execute_with_upload_progress(binary(&url, selected), progress.clone()),
    )
    .await;
    assert!(result.is_err());
    tokio::time::sleep(Duration::from_millis(80)).await;
    let read = progress.snapshot().read;
    tokio::time::sleep(Duration::from_millis(80)).await;
    assert_eq!(read, progress.snapshot().read);
    assert!(read < 64 * 1024 * 1024);
    assert!(progress.snapshot().cancelled);
    server.abort();
}

#[tokio::test]
async fn file_upload_also_works_over_http2() {
    let file = Fixture::bytes(b"h2-file");
    let selected = inspect_upload_file(file.0.clone()).await.unwrap();
    let addr = acw_test_server::spawn_tls_ephemeral(true).unwrap();
    let mut request = binary(&format!("https://{}/echo", addr.addr), selected);
    request.verify_tls = false;
    let run = common::backend().execute(request).await;
    let response = common::response(&run);
    assert_eq!(response.http_version, "HTTP/2");
    let echo: serde_json::Value = serde_json::from_slice(&response.body).unwrap();
    assert_eq!(echo["body"], "h2-file");
}

#[tokio::test]
#[ignore = "Explicit local 255 MiB upload verification"]
async fn a_255_mib_upload_uses_bounded_file_reads() {
    let (echo, progress) = send_file(255 * 1024 * 1024).await;
    assert_eq!(echo["length"], 255 * 1024 * 1024);
    assert_eq!(echo["sum"], 0);
    let observed = progress.snapshot();
    assert_eq!(observed.read, 255 * 1024 * 1024);
    assert!(observed.largest_read <= 65536);
    eprintln!(
        "ACW_UPLOAD_255_MIB_OK bytes={} largest_read={}",
        observed.read, observed.largest_read
    );
}

#[tokio::test]
async fn redirects_replay_uploads_only_when_the_method_is_preserved() {
    let server = acw_test_server::spawn_ephemeral().unwrap();
    let file = Fixture::bytes(b"replay-file");
    let backend = common::backend();
    for code in [302, 303, 307, 308] {
        let selected = inspect_upload_file(file.0.clone()).await.unwrap();
        let first = backend
            .execute(binary(
                &format!("http://{server}/redirect-to?to=/echo&code={code}"),
                selected,
            ))
            .await;
        let acw::domain::Redirect::Follow(next) = acw::domain::classify(&first) else {
            panic!("expected same-origin redirect")
        };
        assert_eq!(next.request.upload.is_some(), code >= 307);
        let run = backend.execute(next.request).await;
        assert!(
            matches!(&run.outcome, RunOutcome::Completed(_)),
            "redirect {code}, reused={}: {:?}",
            run.connection.reused,
            run.outcome
        );
        let echo: serde_json::Value = serde_json::from_slice(&common::response(&run).body).unwrap();
        assert_eq!(echo["body"], if code >= 307 { "replay-file" } else { "" });
    }
}

#[tokio::test]
async fn redirects_do_not_forward_selected_files_to_another_origin() {
    let server = acw_test_server::spawn_ephemeral().unwrap();
    let file = Fixture::bytes(b"private-file");
    let selected = inspect_upload_file(file.0.clone()).await.unwrap();
    let first = common::backend()
        .execute(binary(
            &format!("http://{server}/redirect-to?to=http%3A%2F%2F127.0.0.1%3A9%2Fecho&code=307"),
            selected,
        ))
        .await;
    assert!(matches!(
        acw::domain::classify(&first),
        acw::domain::Redirect::Blocked(_)
    ));
    assert!(matches!(
        acw::domain::inspect_redirect(&first),
        acw::domain::RedirectInspection::Blocked(_)
    ));
}

#[tokio::test]
async fn directories_cannot_be_selected_and_zero_byte_files_can_upload() {
    assert!(inspect_upload_file(std::env::temp_dir()).await.is_err());
    let (echo, progress) = send_file(0).await;
    assert_eq!(echo["length"], 0);
    assert_eq!(progress.snapshot().read, 0);
}

#[tokio::test]
async fn an_early_response_does_not_reuse_an_unfinished_http1_upload() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let (mut first, _) = listener.accept().await.unwrap();
        let mut head = Vec::new();
        while !head.ends_with(b"\r\n\r\n") {
            head.push(first.read_u8().await.unwrap());
            assert!(head.len() < 65536);
        }
        // Reject before consuming the upload, and keep the socket open. Reusing
        // it would queue the next request behind a body the peer never reads.
        first
            .write_all(b"HTTP/1.1 413 Payload Too Large\r\nContent-Length: 0\r\n\r\n")
            .await
            .unwrap();
        let (mut second, _) = listener.accept().await.unwrap();
        let mut head = Vec::new();
        while !head.ends_with(b"\r\n\r\n") {
            head.push(second.read_u8().await.unwrap());
            assert!(head.len() < 65536);
        }
        second
            .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok")
            .await
            .unwrap();
        drop(first);
    });
    let file = Fixture::sparse(16 * 1024 * 1024);
    let selected = inspect_upload_file(file.0.clone()).await.unwrap();
    let backend = common::backend();
    let url = format!("http://{address}/upload");
    let progress = UploadProgress::default();
    let first = backend
        .execute_with_upload_progress(binary(&url, selected), progress.clone())
        .await;
    assert_eq!(common::response(&first).status, 413);
    assert!(progress.snapshot().read < progress.snapshot().total);
    let mut next = common::spec(&url);
    next.timeout = Duration::from_secs(2);
    let second = backend.execute(next).await;
    server.abort();
    assert_eq!(common::response(&second).body, b"ok");
    assert!(!second.connection.reused);
}
