// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_conspectus_core::{DocumentError, PageSource};
use aurea_conspectus_pdf::PdfDocument;

use crate::support::red_left_half;

#[test]
fn a_pdf_reports_its_pages_and_their_size_in_96th_inch_pixels() {
    let document = PdfDocument::open(red_left_half(3, 144, 72)).expect("valid PDF");
    assert_eq!(document.page_count(), 3);
    let size = document.page_size(0).unwrap();
    // 144 x 72 points = 192 x 96 pixels.
    assert_eq!((size.width.round(), size.height.round()), (192.0, 96.0));
    assert!(document.page_size(3).is_none());
}

#[test]
fn empty_and_damaged_input_is_refused_with_a_reason() {
    assert!(matches!(
        PdfDocument::open(Vec::new()),
        Err(DocumentError::Empty)
    ));
    assert!(matches!(
        PdfDocument::open(b"%PDF-1.4 this is not a pdf".to_vec()),
        Err(DocumentError::Corrupt)
    ));
    assert!(matches!(
        PdfDocument::open(b"plain text".to_vec()),
        Err(DocumentError::Corrupt)
    ));
}
