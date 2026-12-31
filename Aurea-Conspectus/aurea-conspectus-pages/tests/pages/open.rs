// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_conspectus_core::{DocumentError, Rotation};
use aurea_conspectus_pages::{PageEditor, PagesError};

use crate::support::*;

const AES_256: &[u8] =
    include_bytes!("../../../aurea-conspectus-pdf/tests/pdf/fixtures/locked-aes256.pdf");

#[test]
fn a_pdf_opens_and_is_written_back_with_all_its_pages() {
    let mut editor = PageEditor::open(&pdf_with_widths(&[100, 200, 300])).unwrap();
    assert_eq!(editor.page_count(), 3);
    assert_eq!(widths(&editor.to_bytes().unwrap()), [100, 200, 300]);
}

#[test]
fn empty_and_damaged_input_is_refused_with_a_reason() {
    assert_eq!(
        PageEditor::open(&[]).err(),
        Some(PagesError::Document(DocumentError::Empty))
    );
    assert_eq!(
        PageEditor::open(b"this is not a pdf").err(),
        Some(PagesError::Document(DocumentError::Corrupt))
    );
}

#[test]
fn a_protected_pdf_needs_its_password_and_is_written_back_unprotected() {
    assert_eq!(
        PageEditor::open(AES_256).err(),
        Some(PagesError::Document(DocumentError::PasswordRequired))
    );
    assert_eq!(
        PageEditor::open_with_password(AES_256, "wrong").err(),
        Some(PagesError::Document(DocumentError::WrongPassword))
    );
    let mut editor = PageEditor::open_with_password(AES_256, "conspectus").unwrap();
    editor.rotate(&[0], Rotation::Quarter).unwrap();
    let saved = editor.to_bytes().unwrap();
    assert!(
        PageEditor::open(&saved).is_ok(),
        "no password is asked any more"
    );
}
