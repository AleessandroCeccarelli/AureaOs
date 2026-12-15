use super::super::ClipboardTextSource;

#[test]
fn text_source_preserves_utf8_bytes() {
    let source = ClipboardTextSource::new("AureaOS — Roma").unwrap();
    assert_eq!(source.as_bytes(), "AureaOS — Roma".as_bytes());
}

#[test]
fn text_source_accepts_empty_text() {
    let source = ClipboardTextSource::new("").unwrap();
    assert!(source.as_bytes().is_empty());
}
