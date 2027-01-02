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

mod as_a_page_source {
    use aurea_conspectus_core::{ImageDocument, PageSource, RenderError};

    use super::tiny_bmp;

    fn document() -> ImageDocument {
        ImageDocument::open(&tiny_bmp()).expect("a valid BMP opens")
    }

    #[test]
    fn an_image_is_one_page() {
        let document = document();
        assert_eq!(document.page_count(), 1);
        assert!(PageSource::page_size(&document, 0).is_some());
        assert!(PageSource::page_size(&document, 1).is_none());
        assert_eq!(
            document.render(1, 1.0).unwrap_err(),
            RenderError::NoSuchPage
        );
    }

    #[test]
    fn at_scale_one_the_pixels_are_the_image() {
        let page = document().render(0, 1.0).unwrap();
        assert_eq!((page.width(), page.height()), (2, 1));
        assert_eq!(&page.rgba()[0..4], &[255, 0, 0, 255]);
        assert_eq!(&page.rgba()[4..8], &[0, 0, 255, 255]);
    }

    #[test]
    fn enlarging_keeps_the_sides_and_blends_the_middle() {
        let page = document().render(0, 8.0).unwrap();
        assert_eq!((page.width(), page.height()), (16, 8));
        assert_eq!(&page.rgba()[0..4], &[255, 0, 0, 255]);
        let last = (15 * 4) as usize;
        assert_eq!(&page.rgba()[last..last + 4], &[0, 0, 255, 255]);
        let middle = (8 * 4) as usize;
        let blended = &page.rgba()[middle..middle + 3];
        assert!(blended[0] > 0 && blended[0] < 255, "{blended:?}");
    }

    #[test]
    fn shrinking_averages_the_pixels_it_covers() {
        let page = document().render(0, 0.5).unwrap();
        assert_eq!((page.width(), page.height()), (1, 1));
        let pixel = &page.rgba()[0..4];
        assert!(
            (126..=129).contains(&pixel[0]) && (126..=129).contains(&pixel[2]),
            "{pixel:?}"
        );
        assert_eq!(pixel[3], 255);
    }

    #[test]
    fn a_page_too_large_to_draw_is_refused() {
        assert_eq!(
            document().render(0, 100_000.0).unwrap_err(),
            RenderError::TooLarge
        );
    }
}
