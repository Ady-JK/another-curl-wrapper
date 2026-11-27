use super::*;
use crate::domain::*;
use std::sync::{Arc, atomic::AtomicBool};
fn run(body: Vec<u8>) -> Arc<HistoryEntry> {
    Arc::new(HistoryEntry {
        number: 1,
        request_id: 1,
        run: RequestRun {
            request: RequestSpec::get(url::Url::parse("http://127.0.0.1/").unwrap()),
            timings: Default::default(),
            connection: Default::default(),
            outcome: RunOutcome::Completed(ResponseSnapshot {
                status: 200,
                http_version: "HTTP/1.1".into(),
                body,
                ..Default::default()
            }),
        },
    })
}
#[test]
fn shared_presentation_never_copies_or_truncates_large_source() {
    let source = format!(r#"{{"text":"{}TAIL"}}"#, "☕".repeat(400000));
    let entry = run(source.as_bytes().to_vec());
    for raw in [false, true] {
        let shown = present_shared(entry.clone(), raw, &AtomicBool::new(false)).unwrap();
        let index = shown.indexed.as_ref().unwrap();
        let RunOutcome::Completed(response) = &entry.run.outcome else {
            unreachable!()
        };
        assert_eq!(index.bytes().as_ptr(), response.body.as_ptr());
        assert_eq!(shown.hidden_bytes, 0);
        assert!(
            shown
                .rows(shown.row_count() - 2..shown.row_count())
                .iter()
                .any(|r| r.text.contains("TAIL"))
        );
        assert_eq!(shown.full_copy_text().unwrap(), source);
    }
}
#[test]
fn source_search_matches_formatted_search_for_identifiers_and_split_values() {
    let source = format!(
        r#"{{"key":"{}aBcDeF ☕ tail","key2":true,"abc":129.00}}"#,
        "x".repeat(MAX_ROW_BYTES - 13)
    );
    for pretty in [false, true] {
        let index =
            DocumentIndex::build(source.as_bytes(), pretty, &AtomicBool::new(false)).unwrap();
        for query in ["ABCDEF", "key", "TAIL", "☕", "missing", "true", "129.00"] {
            let fast = super::document_search::search_index(
                &index,
                source.as_bytes(),
                query,
                &AtomicBool::new(false),
            )
            .unwrap();
            let formatted = super::document_search::search_rows(
                index.iter(source.as_bytes()),
                query,
                &AtomicBool::new(false),
            )
            .unwrap();
            assert_eq!(fast.matches, formatted.matches, "query {query}");
        }
    }
}
#[test]
fn plain_unicode_rows_stay_bounded_and_large_raw_json_keeps_colors() {
    let source = "é☕".repeat(10000);
    let index = DocumentIndex::build(source.as_bytes(), false, &AtomicBool::new(false)).unwrap();
    let rows = index.rows(source.as_bytes(), 0..index.len());
    assert!(rows.iter().all(|r| r.text.len() <= MAX_ROW_BYTES));
    assert_eq!(
        rows.iter().map(|r| r.text.as_str()).collect::<String>(),
        source
    );
    assert_eq!(present_raw(br#"{"a":1}"#).kind, BodyKind::Json);
}
#[test]
fn small_response_pretty_keeps_duplicate_keys_and_escaped_lexemes() {
    let source = br#"{"x":129.00,"x":2,"path":"a\/b","$serde_json::private::Number":"123"}"#;
    let shown = present_shared(run(source.to_vec()), false, &AtomicBool::new(false)).unwrap();
    let text = shown.full_copy_text().unwrap();
    assert_eq!(text.matches("\"x\"").count(), 2);
    assert!(text.contains("129.00") && text.contains(r#"a\/b"#));
}

#[test]
fn accelerated_search_matches_reference_across_scan_and_row_boundaries() {
    let source = format!(
        "{{\"text\":\"{}AbC☕DeF{}abC☕dEf\",\"other\":\"abC☕dEf\"}}",
        "x".repeat(65_525),
        "z".repeat(65_531)
    );
    let cancel = AtomicBool::new(false);
    for pretty in [false, true] {
        let index = DocumentIndex::build(source.as_bytes(), pretty, &cancel).unwrap();
        for query in ["ABC☕DEF", "☕", "☕dEf", "text", "\"other\":", "missing"] {
            let fast =
                super::document_search::search_index(&index, source.as_bytes(), query, &cancel)
                    .unwrap();
            let reference =
                super::document_search::search_rows(index.iter(source.as_bytes()), query, &cancel)
                    .unwrap();
            assert_eq!(
                fast.matches, reference.matches,
                "pretty={pretty} query={query}"
            );
        }
        assert!(
            super::document_search::search_index(
                &index,
                source.as_bytes(),
                "missing",
                &AtomicBool::new(true)
            )
            .is_none()
        );
    }
}
