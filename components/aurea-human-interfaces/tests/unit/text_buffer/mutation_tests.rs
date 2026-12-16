use super::super::TextBuffer;

#[test]
fn inserting_text_replaces_selection_and_supports_unicode() {
    let mut buffer = TextBuffer::with_text("AureaOS");
    buffer.begin_selection(0);
    buffer.update_selection(5);
    buffer.end_selection();
    buffer.insert_text("Àurea");
    assert_eq!(buffer.text(), "ÀureaOS");
    assert_eq!(buffer.selected_text(), None);
}

#[test]
fn backspace_and_forward_delete_remove_one_unicode_scalar() {
    let mut buffer = TextBuffer::with_text("caffè");
    assert!(buffer.backspace());
    assert_eq!(buffer.text(), "caff");
    buffer.set_cursor(1);
    assert!(buffer.delete_forward());
    assert_eq!(buffer.text(), "cff");
}
