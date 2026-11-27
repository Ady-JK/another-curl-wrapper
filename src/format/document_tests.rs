use super::TokenKind;
use super::document::*;
use std::sync::atomic::AtomicBool;
fn index(source: &str, pretty: bool) -> DocumentIndex {
    DocumentIndex::build(source.as_bytes(), pretty, &AtomicBool::new(false)).unwrap()
}
#[test]
fn pretty_index_preserves_lexical_data_and_highlights_roles() {
    let source = r#"{"z":129.00,"a":"a\/é\"b","ok":true,"n":null,"x":[],"x":{}}"#;
    let doc = index(source, true);
    assert!(doc.is_json());
    let rows = doc.rows(source.as_bytes(), 0..doc.len());
    let text = rows
        .iter()
        .map(|r| r.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(text.contains("129.00") && text.contains(r#"a\/é\"b"#));
    assert_eq!(text.matches("\"x\"").count(), 2);
    for kind in [
        TokenKind::Key,
        TokenKind::String,
        TokenKind::Number,
        TokenKind::Literal,
        TokenKind::Punct,
    ] {
        assert!(rows.iter().any(|r| r.spans.iter().any(|(_, k)| *k == kind)));
    }
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(source).unwrap(),
        serde_json::from_str::<serde_json::Value>(&text).unwrap()
    );
}
#[test]
fn sparse_seek_and_chunked_unicode_reach_the_entire_source() {
    let source = format!(
        "[{}]",
        (0..12000)
            .map(|i| format!(r#"{{"n":{i},"s":"☕"}}"#))
            .collect::<Vec<_>>()
            .join(",")
    );
    let doc = index(&source, true);
    let all = doc.rows(source.as_bytes(), 0..doc.len());
    for from in [0, 63, 64, 65, 1900, doc.len() - 17] {
        assert_eq!(
            doc.rows(source.as_bytes(), from..(from + 17).min(doc.len())),
            all[from..(from + 17).min(doc.len())]
        );
    }
    assert!(doc.index_bytes() < doc.len() * 2);
    let source = format!("\"{}\"", "é☕".repeat(20000));
    for pretty in [true, false] {
        let doc = index(&source, pretty);
        let rows = doc.rows(source.as_bytes(), 0..doc.len());
        assert!(rows.len() > 10 && rows.iter().all(|r| r.text.len() <= MAX_ROW_BYTES));
        assert_eq!(
            rows.iter().map(|r| r.text.as_str()).collect::<String>(),
            source
        );
        assert!(rows[1].continued);
        assert!(rows.iter().all(|r| {
            r.spans.iter().all(|(range, kind)| {
                *kind == TokenKind::String
                    && r.text.is_char_boundary(range.start)
                    && r.text.is_char_boundary(range.end)
            })
        }));
    }
}
#[test]
fn invalid_json_is_plain_text_and_raw_preserves_spacing() {
    for source in ["{bad}", "{\"a\":01}", "[true,]", "{\"x\":\"\\q\"}"] {
        let doc = index(source, true);
        assert!(!doc.is_json());
        assert_eq!(
            doc.rows(source.as_bytes(), 0..doc.len())
                .iter()
                .map(|r| r.text.as_str())
                .collect::<String>(),
            source
        );
    }
    let source = "{ \"x\" : [1, 2] }\n  ";
    let doc = index(source, false);
    assert_eq!(
        doc.rows(source.as_bytes(), 0..doc.len())
            .iter()
            .map(|r| r.text.as_str())
            .collect::<Vec<_>>()
            .join("\n"),
        source
    );
    assert!(DocumentIndex::build(&[255], true, &AtomicBool::new(false)).is_err());
    assert!(DocumentIndex::build(b"{}", true, &AtomicBool::new(true)).is_err());
}
