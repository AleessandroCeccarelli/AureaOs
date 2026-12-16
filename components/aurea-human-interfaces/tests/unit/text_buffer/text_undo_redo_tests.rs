// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Human Interfaces
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_human_interfaces::controls::text::TextBuffer;

#[test]
fn undo_restores_text_and_redo_reapplies_it() {
    let mut buffer = TextBuffer::with_text("Roma");
    buffer.insert_text(" Aurea");
    assert_eq!(buffer.text(), "Roma Aurea");
    assert!(buffer.can_undo());
    assert!(!buffer.can_redo());

    assert!(buffer.undo());
    assert_eq!(buffer.text(), "Roma");
    assert!(!buffer.can_undo());
    assert!(buffer.can_redo());

    assert!(buffer.redo());
    assert_eq!(buffer.text(), "Roma Aurea");
}

#[test]
fn a_new_edit_discards_the_redo_branch() {
    let mut buffer = TextBuffer::with_text("A");
    buffer.insert_text("B");
    assert!(buffer.undo());
    buffer.insert_text("C");
    assert_eq!(buffer.text(), "AC");
    assert!(!buffer.can_redo());
}

#[test]
fn undo_restores_selection_when_replacing_selected_text() {
    let mut buffer = TextBuffer::with_text("AureaOS");
    buffer.begin_selection(0);
    buffer.update_selection(5);
    buffer.end_selection();
    buffer.insert_text("Roma");

    assert_eq!(buffer.text(), "RomaOS");
    assert!(buffer.undo());
    assert_eq!(buffer.text(), "AureaOS");
    assert_eq!(buffer.selected_text(), Some("Aurea"));
}

#[test]
fn undo_history_is_bounded_to_the_most_recent_revisions() {
    let mut buffer = TextBuffer::with_text("");
    for _ in 0..65 {
        buffer.insert_text("x");
    }

    for _ in 0..64 {
        assert!(buffer.undo());
    }
    assert_eq!(buffer.text(), "x");
    assert!(!buffer.can_undo());
}

#[test]
fn oversized_document_revision_is_not_retained_in_undo_history() {
    let mut buffer = TextBuffer::with_text("x".repeat(4 * 1024 * 1024 + 1));
    buffer.insert_text("y");

    assert_eq!(buffer.text().len(), 4 * 1024 * 1024 + 2);
    assert!(!buffer.can_undo());
}
