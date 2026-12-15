use super::super::TextBuffer;

#[test]
fn cursor_indices_are_clamped_and_utf8_safe() {
    let mut buffer = TextBuffer::with_text("caffè");
    buffer.set_cursor(4);
    assert_eq!(buffer.cursor_byte_offset(), "caff".len());
    buffer.set_cursor(99);
    assert_eq!(buffer.cursor_byte_offset(), "caffè".len());
}

#[test]
fn left_and_right_navigation_respect_utf8_boundaries() {
    let mut buffer = TextBuffer::with_text("caffè");
    buffer.set_cursor(5);
    buffer.move_left(false);
    assert_eq!(buffer.cursor_byte_offset(), "caff".len());
    buffer.move_right(false);
    assert_eq!(buffer.cursor_byte_offset(), "caffè".len());
}

#[test]
fn keyboard_extension_creates_and_extends_a_selection() {
    let mut buffer = TextBuffer::with_text("AureaOS");
    buffer.set_cursor(2);
    buffer.move_right(true);
    buffer.move_right(true);
    assert_eq!(buffer.selected_text(), Some("re"));
    buffer.move_left(true);
    assert_eq!(buffer.selected_text(), Some("r"));
}
