// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_conspectus_pages::{PageEditor, PagesError};

use crate::support::*;

fn editor() -> PageEditor {
    PageEditor::open(&pdf_with_widths(&[100, 200, 300, 400])).unwrap()
}

#[test]
fn pages_are_deleted() {
    let mut editor = editor();
    editor.delete(&[1, 2]).unwrap();
    assert_eq!(editor.page_count(), 2);
    assert_eq!(widths(&editor.to_bytes().unwrap()), [100, 400]);
}

#[test]
fn the_last_page_cannot_be_deleted() {
    let mut editor = editor();
    assert_eq!(
        editor.delete(&[0, 1, 2, 3]).err(),
        Some(PagesError::NoPagesLeft)
    );
    assert_eq!(
        editor.page_count(),
        4,
        "a refused operation changes nothing"
    );
}

#[test]
fn a_page_moves_to_a_new_position() {
    let mut editor = editor();
    editor.move_page(0, 2).unwrap();
    assert_eq!(widths(&editor.to_bytes().unwrap()), [200, 300, 100, 400]);
    editor.move_page(3, 0).unwrap();
    assert_eq!(widths(&editor.to_bytes().unwrap()), [400, 200, 300, 100]);
}

#[test]
fn arrange_reorders_and_extracts() {
    let mut editor = editor();
    editor.arrange(&[3, 1]).unwrap();
    assert_eq!(widths(&editor.to_bytes().unwrap()), [400, 200]);
}

#[test]
fn page_numbers_are_checked() {
    let mut editor = editor();
    assert_eq!(
        editor.delete(&[9]).err(),
        Some(PagesError::PageOutOfRange { page: 9, count: 4 })
    );
    assert_eq!(
        editor.arrange(&[1, 1]).err(),
        Some(PagesError::DuplicatePage(1))
    );
    assert_eq!(editor.arrange(&[]).err(), Some(PagesError::NoPagesLeft));
}

#[test]
fn pages_keep_the_size_they_inherited_when_the_tree_is_rebuilt() {
    let mut editor = PageEditor::open(&pdf_with_inherited_attributes(300, 3)).unwrap();
    editor.move_page(2, 0).unwrap();
    let saved = editor.to_bytes().unwrap();
    // 300 x 200 with a quarter turn inherited from the old tree node.
    assert_eq!(shown_sizes(&saved), [(200, 300), (200, 300), (200, 300)]);
}
