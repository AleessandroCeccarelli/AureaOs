// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_conspectus_pages::{PageEditor, PagesError};

use crate::support::*;

fn open(widths: &[u32]) -> PageEditor {
    PageEditor::open(&pdf_with_widths(widths)).unwrap()
}

#[test]
fn another_document_is_appended() {
    let mut first = open(&[100, 200]);
    let second = open(&[300, 400]);
    first.append(&second).unwrap();
    assert_eq!(widths(&first.to_bytes().unwrap()), [100, 200, 300, 400]);
    assert_eq!(second.page_count(), 2, "the other document is untouched");
}

#[test]
fn chosen_pages_are_inserted_at_a_position() {
    let mut first = open(&[100, 200]);
    let second = open(&[300, 400, 500]);
    first.insert_pages(&second, &[2, 0], 1).unwrap();
    assert_eq!(widths(&first.to_bytes().unwrap()), [100, 500, 300, 200]);
}

#[test]
fn the_same_document_can_be_inserted_into_itself_twice() {
    let mut first = open(&[100, 200]);
    let copy = open(&[100, 200]);
    first.append(&copy).unwrap();
    first.append(&copy).unwrap();
    assert_eq!(
        widths(&first.to_bytes().unwrap()),
        [100, 200, 100, 200, 100, 200]
    );
}

#[test]
fn inserted_pages_keep_what_they_inherited() {
    let mut first = open(&[100]);
    let second = PageEditor::open(&pdf_with_inherited_attributes(300, 1)).unwrap();
    first.append(&second).unwrap();
    assert_eq!(
        shown_sizes(&first.to_bytes().unwrap()),
        [(100, 200), (200, 300)]
    );
}

#[test]
fn pages_are_checked() {
    let mut first = open(&[100]);
    let second = open(&[300]);
    assert_eq!(
        first.insert_pages(&second, &[1], 0).err(),
        Some(PagesError::PageOutOfRange { page: 1, count: 1 })
    );
    assert_eq!(
        first.insert_pages(&second, &[0], 5).err(),
        Some(PagesError::PageOutOfRange { page: 5, count: 1 })
    );
    assert_eq!(
        first.insert_pages(&second, &[], 0).err(),
        Some(PagesError::NoPagesLeft)
    );
    assert_eq!(first.page_count(), 1);
}
