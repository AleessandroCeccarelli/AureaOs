use super::super::TextBuffer;

#[test]
fn copy_does_not_mutate_and_cut_returns_then_removes_selection() {
    let mut buffer = TextBuffer::with_text("AureaOS");
    buffer.select_all();
    assert_eq!(buffer.copy_selection().as_deref(), Some("AureaOS"));
    assert_eq!(buffer.text(), "AureaOS");
    assert_eq!(buffer.cut_selection().as_deref(), Some("AureaOS"));
    assert_eq!(buffer.text(), "");
}

#[test]
fn paste_replaces_selection_at_the_cursor() {
    let mut buffer = TextBuffer::with_text("AureaOS");
    buffer.begin_selection(5);
    buffer.update_selection(7);
    buffer.end_selection();
    buffer.paste_text("Desk");
    assert_eq!(buffer.text(), "AureaDesk");
}

#[test]
fn empty_selection_and_boundary_deletions_are_noops() {
    let mut buffer = TextBuffer::with_text("ok");
    buffer.begin_selection(1);
    buffer.end_selection();
    assert_eq!(buffer.copy_selection(), None);
    assert_eq!(buffer.cut_selection(), None);
    buffer.set_cursor(0);
    assert!(!buffer.backspace());
    buffer.set_cursor(2);
    assert!(!buffer.delete_forward());
}
