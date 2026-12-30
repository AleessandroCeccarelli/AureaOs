// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_conspectus_core::{PageSource, RenderError};
use aurea_conspectus_pdf::PdfDocument;

use crate::support::red_left_half;

fn pixel(page: &aurea_conspectus_core::RasterPage, x: u32, y: u32) -> [u8; 4] {
    let at = ((y * page.width() + x) * 4) as usize;
    page.rgba()[at..at + 4].try_into().unwrap()
}

#[test]
fn a_page_is_drawn_on_white_with_its_content() {
    let document = PdfDocument::open(red_left_half(1, 144, 72)).unwrap();
    let page = document.render(0, 1.0).unwrap();
    assert_eq!((page.width(), page.height()), (192, 96));
    assert_eq!(pixel(&page, 20, 48), [255, 0, 0, 255]);
    assert_eq!(pixel(&page, 170, 48), [255, 255, 255, 255]);
}

#[test]
fn scale_changes_the_pixel_size() {
    let document = PdfDocument::open(red_left_half(1, 144, 72)).unwrap();
    let page = document.render(0, 2.0).unwrap();
    assert_eq!((page.width(), page.height()), (384, 192));
    assert_eq!(pixel(&page, 40, 100), [255, 0, 0, 255]);
}

#[test]
fn a_missing_page_or_a_silly_scale_is_an_error_not_a_panic() {
    let document = PdfDocument::open(red_left_half(1, 144, 72)).unwrap();
    assert_eq!(
        document.render(1, 1.0).unwrap_err(),
        RenderError::NoSuchPage
    );
    assert_eq!(document.render(0, 0.0).unwrap_err(), RenderError::TooLarge);
    assert_eq!(
        document.render(0, 1.0e9).unwrap_err(),
        RenderError::TooLarge
    );
}

#[test]
fn every_page_of_a_long_document_can_be_drawn() {
    let document = PdfDocument::open(red_left_half(5, 100, 100)).unwrap();
    for page in 0..document.page_count() {
        assert!(document.render(page, 0.5).is_ok());
    }
}
