// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Human Interfaces
// Copyright (C) 2026 Alessandro Ceccarelli

use super::TextBuffer;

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
    assert_eq!(buffer.text(), "aff");
}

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
