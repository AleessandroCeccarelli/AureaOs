// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_conspectus_core::Rotation;
use aurea_conspectus_pages::{PageEditor, PagesError};

use crate::support::*;

#[test]
fn a_page_is_turned_and_the_renderer_shows_it_turned() {
    let mut editor = PageEditor::open(&pdf_with_widths(&[100, 300])).unwrap();
    editor.rotate(&[1], Rotation::Quarter).unwrap();
    assert_eq!(editor.rotation_of(0).unwrap(), Rotation::None);
    assert_eq!(editor.rotation_of(1).unwrap(), Rotation::Quarter);
    let saved = editor.to_bytes().unwrap();
    assert_eq!(shown_sizes(&saved), [(100, 200), (200, 300)]);
}

#[test]
fn turns_add_up_and_wrap_around() {
    let mut editor = PageEditor::open(&pdf_with_widths(&[100])).unwrap();
    editor.rotate(&[0], Rotation::ThreeQuarters).unwrap();
    editor.rotate(&[0], Rotation::Half).unwrap();
    assert_eq!(editor.rotation_of(0).unwrap(), Rotation::Quarter);
    editor.rotate(&[0], Rotation::ThreeQuarters).unwrap();
    assert_eq!(editor.rotation_of(0).unwrap(), Rotation::None);
}

#[test]
fn an_inherited_rotation_is_the_starting_point() {
    let mut editor = PageEditor::open(&pdf_with_inherited_attributes(300, 1)).unwrap();
    assert_eq!(editor.rotation_of(0).unwrap(), Rotation::Quarter);
    editor.rotate(&[0], Rotation::Quarter).unwrap();
    assert_eq!(editor.rotation_of(0).unwrap(), Rotation::Half);
}

#[test]
fn rotation_follows_the_page_when_pages_move() {
    let mut editor = PageEditor::open(&pdf_with_widths(&[100, 300])).unwrap();
    editor.rotate(&[0], Rotation::Quarter).unwrap();
    editor.move_page(0, 1).unwrap();
    assert_eq!(editor.rotation_of(1).unwrap(), Rotation::Quarter);
    assert_eq!(editor.rotation_of(0).unwrap(), Rotation::None);
}

#[test]
fn page_numbers_are_checked() {
    let mut editor = PageEditor::open(&pdf_with_widths(&[100])).unwrap();
    assert_eq!(
        editor.rotate(&[1], Rotation::Half).err(),
        Some(PagesError::PageOutOfRange { page: 1, count: 1 })
    );
    assert!(editor.rotation_of(5).is_err());
}
