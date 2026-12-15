use super::super::TextBuffer;

#[test]
fn creates_empty_and_initialized_buffers() {
    let empty = TextBuffer::new();
    assert_eq!(empty.text(), "");
    assert_eq!(empty.cursor_byte_offset(), 0);
    let initialized = TextBuffer::with_text("Aurea");
    assert_eq!(initialized.text(), "Aurea");
    assert_eq!(initialized.cursor_byte_offset(), 5);
}

#[test]
fn set_text_resets_cursor_and_selection() {
    let mut buffer = TextBuffer::with_text("old");
    buffer.select_all();
    buffer.set_text("nuovo");
    assert_eq!(buffer.text(), "nuovo");
    assert_eq!(buffer.cursor_byte_offset(), 5);
    assert_eq!(buffer.selection(), None);
}
