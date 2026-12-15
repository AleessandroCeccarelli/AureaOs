use aurea_human_interfaces::controls::text::TextBuffer;

#[test]
fn copy_selection_returns_selected_utf8_text() {
    let mut buffer = TextBuffer::with_text("AureaOS");
    buffer.begin_selection(0);
    buffer.update_selection(6);
    buffer.end_selection();
    assert_eq!(buffer.copy_selection().as_deref(), Some("AureaO"));
}

#[test]
fn cut_selection_removes_only_selected_text() {
    let mut buffer = TextBuffer::with_text("AureaOS");
    buffer.begin_selection(0);
    buffer.update_selection(6);
    buffer.end_selection();
    assert_eq!(buffer.cut_selection().as_deref(), Some("AureaO"));
    assert_eq!(buffer.text(), "S");
}

#[test]
fn paste_replaces_the_active_selection() {
    let mut buffer = TextBuffer::with_text("AureaOS");
    buffer.begin_selection(0);
    buffer.update_selection(6);
    buffer.end_selection();
    buffer.paste_text("Roma");
    assert_eq!(buffer.text(), "RomaS");
}
