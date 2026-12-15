use aurea_human_interfaces::controls::text::TextBuffer;

#[test]
fn delete_selection_removes_selected_text_only() {
    let mut buffer = TextBuffer::with_text("AureaOS");
    buffer.begin_selection(1);
    buffer.update_selection(5);
    buffer.end_selection();
    assert!(buffer.delete_selection());
    assert_eq!(buffer.text(), "AOS");
}

#[test]
fn delete_selection_without_selection_does_not_remove_adjacent_text() {
    let mut buffer = TextBuffer::with_text("AureaOS");
    buffer.set_cursor(3);
    assert!(!buffer.delete_selection());
    assert_eq!(buffer.text(), "AureaOS");
}
