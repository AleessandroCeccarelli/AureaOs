use super::super::TextBuffer;

#[test]
fn pointer_drag_selects_forward_and_backward() {
    let mut buffer = TextBuffer::with_text("AureaOS");
    buffer.begin_selection(1);
    assert!(buffer.update_selection(5));
    buffer.end_selection();
    assert_eq!(buffer.selected_text(), Some("urea"));
    buffer.begin_selection(6);
    assert!(buffer.update_selection(2));
    buffer.end_selection();
    assert_eq!(buffer.selected_text(), Some("reaO"));
}

#[test]
fn selection_update_requires_an_active_primary_drag() {
    let mut buffer = TextBuffer::with_text("test");
    assert!(!buffer.update_selection(2));
    buffer.begin_selection(0);
    assert!(buffer.update_selection(2));
}

#[test]
fn select_all_and_clear_selection_preserve_text() {
    let mut buffer = TextBuffer::with_text("Aurea");
    buffer.select_all();
    assert_eq!(buffer.selected_text(), Some("Aurea"));
    buffer.clear_selection();
    assert_eq!(buffer.selected_text(), None);
    assert_eq!(buffer.text(), "Aurea");
}
