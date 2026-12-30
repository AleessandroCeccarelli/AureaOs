// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_conspectus_core::{DocumentError, ImageDocument};

/// A 2x1 24-bit BMP: one red pixel, one blue pixel.
fn tiny_bmp() -> Vec<u8> {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"BM");
    bytes.extend_from_slice(&(14u32 + 40 + 8).to_le_bytes());
    bytes.extend_from_slice(&[0; 4]);
    bytes.extend_from_slice(&54u32.to_le_bytes());
    bytes.extend_from_slice(&40u32.to_le_bytes());
    bytes.extend_from_slice(&2i32.to_le_bytes());
    bytes.extend_from_slice(&1i32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&24u16.to_le_bytes());
    bytes.extend_from_slice(&[0; 24]);
    bytes.extend_from_slice(&[0, 0, 255, 255, 0, 0, 0, 0]);
    bytes
}

#[test]
fn an_image_opens_as_a_single_page_with_its_pixel_size() {
    let document = ImageDocument::open(&tiny_bmp()).expect("a valid BMP opens");
    let size = document.page_size();
    assert_eq!((size.width, size.height), (2.0, 1.0));
    assert_eq!(document.image().pixels().len(), 2 * 4);
}

#[test]
fn empty_and_unrecognised_input_is_refused_with_a_reason() {
    assert_eq!(ImageDocument::open(b"").unwrap_err(), DocumentError::Empty);
    assert_eq!(
        ImageDocument::open(b"just some text").unwrap_err(),
        DocumentError::Unsupported
    );
}

#[test]
fn a_truncated_image_is_an_error_not_a_panic() {
    let bytes = tiny_bmp();
    assert!(matches!(
        ImageDocument::open(&bytes[..30]),
        Err(DocumentError::Image(_))
    ));
}
