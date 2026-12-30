// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

//! Password-protected PDFs. The fixtures were made with `qpdf` from a one-page
//! PDF whose left half is red; the user password is `conspectus`.

use aurea_conspectus_core::{DocumentError, PageSource};
use aurea_conspectus_pdf::PdfDocument;

const AES_256: &[u8] = include_bytes!("fixtures/locked-aes256.pdf");
const AES_128: &[u8] = include_bytes!("fixtures/locked-aes128.pdf");
const OWNER_ONLY: &[u8] = include_bytes!("fixtures/owner-only.pdf");

fn is_red_left(document: &PdfDocument) -> bool {
    let page = document.render(0, 1.0).unwrap();
    let at = ((48 * page.width() + 20) * 4) as usize;
    page.rgba()[at..at + 4] == [255, 0, 0, 255]
}

#[test]
fn a_protected_pdf_asks_for_a_password_instead_of_opening() {
    for bytes in [AES_256, AES_128] {
        assert!(matches!(
            PdfDocument::open(bytes.to_vec()),
            Err(DocumentError::PasswordRequired)
        ));
    }
}

#[test]
fn the_right_password_opens_and_draws_the_document() {
    for bytes in [AES_256, AES_128] {
        let document = PdfDocument::open_with_password(bytes.to_vec(), "conspectus").unwrap();
        assert_eq!(document.page_count(), 1);
        assert!(is_red_left(&document));
    }
}

#[test]
fn a_wrong_or_empty_password_is_reported_so_the_dialog_can_ask_again() {
    for password in ["nope", "", "Conspectus"] {
        assert!(matches!(
            PdfDocument::open_with_password(AES_256.to_vec(), password),
            Err(DocumentError::WrongPassword)
        ));
    }
}

#[test]
fn a_file_with_only_an_owner_password_opens_without_asking() {
    let document = PdfDocument::open(OWNER_ONLY.to_vec()).expect("no user password needed");
    assert!(is_red_left(&document));
}

#[test]
fn giving_a_password_to_an_unprotected_pdf_does_no_harm() {
    let plain = crate::support::red_left_half(1, 144, 72);
    assert!(PdfDocument::open_with_password(plain, "anything").is_ok());
}
