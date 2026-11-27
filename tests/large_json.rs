//! Explicit, local large-payload checks. Ignored in normal tests; one fixture at a time.
use acw::format::{DocumentIndex, MAX_ROW_BYTES, TokenKind};
use std::{sync::atomic::AtomicBool, time::Instant};
const SIZE: usize = 255 * 1024 * 1024;
fn check(body: Vec<u8>, json: bool, pretty: bool, label: &str) {
    assert_eq!(body.len(), SIZE);
    let started = Instant::now();
    let index = DocumentIndex::build(&body, pretty, &AtomicBool::new(false)).unwrap();
    let index_time = started.elapsed();
    assert_eq!(index.is_json(), json);
    assert!(!index.is_empty());
    assert!(index.index_bytes() < 64 * 1024 * 1024);
    let mut worst = std::time::Duration::ZERO;
    for part in [0, 1, 7, 16, 31, 63, 64, 65, 99, 100] {
        let first = (index.len().saturating_sub(40) * part) / 100;
        let started = Instant::now();
        let rows = index.rows(&body, first..(first + 40).min(index.len()));
        worst = worst.max(started.elapsed());
        assert!(!rows.is_empty());
        assert!(rows.iter().all(|r| r.text.len() <= MAX_ROW_BYTES));
        if json {
            assert!(rows.iter().any(|r| !r.spans.is_empty()));
        }
    }
    let last = index.rows(&body, index.len() - 1..index.len());
    assert!(last[0].text.ends_with(['}', ']', '"', ' ']));
    eprintln!(
        "ACW_LARGE_JSON {label} bytes={} rows={} index_bytes={} prepare_ms={:.3} worst_seek_ms={:.3}",
        body.len(),
        index.len(),
        index.index_bytes(),
        index_time.as_secs_f64() * 1000.,
        worst.as_secs_f64() * 1000.
    );
}
#[test]
#[ignore = "explicit 255 MiB local fixture"]
fn records_255_mib_pretty_and_raw() {
    let record =
        br#"{"id":129.00,"name":"local\u2615","active":true,"value":null,"tags":[1,2,3]},"#;
    for pretty in [true, false] {
        let mut body = Vec::with_capacity(SIZE);
        body.extend_from_slice(b"{\"rows\":[");
        while body.len() + record.len() + 32 < SIZE {
            body.extend_from_slice(record);
        }
        body.extend_from_slice(b"0],\"padding\":\"");
        body.resize(SIZE - 2, b'x');
        body.extend_from_slice(b"\"}");
        check(
            body,
            true,
            pretty,
            if pretty {
                "records-pretty"
            } else {
                "records-raw"
            },
        );
    }
}
#[test]
#[ignore = "explicit 255 MiB local fixture"]
fn a_single_255_mib_string_keeps_its_last_byte_and_color() {
    let mut body = vec![b'x'; SIZE];
    body[0] = b'"';
    body[SIZE - 1] = b'"';
    let index = DocumentIndex::build(&body, true, &AtomicBool::new(false)).unwrap();
    assert!(
        index.rows(&body, index.len() - 1..index.len())[0]
            .spans
            .iter()
            .all(|(_, k)| *k == TokenKind::String)
    );
    check(body, true, true, "single-string");
}
#[test]
#[ignore = "explicit 255 MiB local fixture"]
fn tiny_values_do_not_allocate_a_row_table_or_a_json_tree() {
    let mut body = Vec::with_capacity(SIZE);
    body.push(b'[');
    while body.len() + 2 < SIZE {
        body.extend_from_slice(b"0,");
    }
    body.pop();
    body.push(b']');
    body.resize(SIZE, b' ');
    check(body, true, true, "tiny-values");
}
#[test]
#[ignore = "explicit 255 MiB local fixture"]
fn malformed_large_response_keeps_full_plain_text_access() {
    let mut body = vec![b'x'; SIZE];
    body[..9].copy_from_slice(b"{\"data\":\"");
    body[SIZE - 1] = b'}';
    check(body, false, true, "invalid-json");
}
