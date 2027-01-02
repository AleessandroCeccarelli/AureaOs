// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_conspectus_core::{ImageDocument, PageSource};
use aurea_conspectus_layout::layout_image;

use crate::support::open;

/// A `width` x `height` 24-bit BMP filled with one red colour.
fn red_bmp(width: u32, height: u32) -> Vec<u8> {
    let row = (width * 3).div_ceil(4) * 4;
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"BM");
    bytes.extend_from_slice(&(54 + row * height).to_le_bytes());
    bytes.extend_from_slice(&[0; 4]);
    bytes.extend_from_slice(&54u32.to_le_bytes());
    bytes.extend_from_slice(&40u32.to_le_bytes());
    bytes.extend_from_slice(&(width as i32).to_le_bytes());
    bytes.extend_from_slice(&(height as i32).to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&24u16.to_le_bytes());
    bytes.extend_from_slice(&[0; 24]);
    for _ in 0..height {
        for _ in 0..width {
            bytes.extend_from_slice(&[0, 0, 255]);
        }
        bytes.resize(bytes.len() + (row - width * 3) as usize, 0);
    }
    bytes
}

fn pixel(rgba: &[u8], width: u32, x: u32, y: u32) -> [u8; 3] {
    let at = ((y * width + x) * 4) as usize;
    [rgba[at], rgba[at + 1], rgba[at + 2]]
}

#[test]
fn a_tall_picture_is_centred_on_a_portrait_a4_page() {
    let image = ImageDocument::open(&red_bmp(30, 60)).unwrap();
    let layout = layout_image(&image, Some("photo"));
    assert_eq!(layout.page_count, 1);
    let document = open(&layout);
    let size = document.page_size(0).unwrap();
    assert!(
        (size.width - 793.7).abs() < 1.0 && (size.height - 1122.5).abs() < 1.0,
        "{size:?}"
    );

    let page = document.render(0, 1.0).unwrap();
    let (w, h) = (page.width(), page.height());
    assert_eq!(pixel(page.rgba(), w, w / 2, h / 2), [255, 0, 0]);
    // The margin stays paper white.
    assert_eq!(pixel(page.rgba(), w, 5, 5), [255, 255, 255]);
    assert_eq!(pixel(page.rgba(), w, w - 5, h / 2), [255, 255, 255]);
}

#[test]
fn a_wide_picture_gets_a_landscape_page() {
    let image = ImageDocument::open(&red_bmp(80, 20)).unwrap();
    let document = open(&layout_image(&image, None));
    let size = document.page_size(0).unwrap();
    assert!(size.width > size.height);
    let page = document.render(0, 1.0).unwrap();
    let (w, h) = (page.width(), page.height());
    assert_eq!(pixel(page.rgba(), w, w / 2, h / 2), [255, 0, 0]);
}

#[test]
fn a_small_picture_is_enlarged_to_fill_the_margins_keeping_proportions() {
    let image = ImageDocument::open(&red_bmp(10, 10)).unwrap();
    let document = open(&layout_image(&image, None));
    let page = document.render(0, 1.0).unwrap();
    let (w, h) = (page.width(), page.height());
    // Square picture on a portrait page: as wide as the margins allow.
    let inside = |x: u32| pixel(page.rgba(), w, x, h / 2) == [255, 0, 0];
    // The backend measures in 96 dpi pixels: the 36 pt margin is 48 px.
    assert!(inside(56) && inside(w - 56));
    assert!(!inside(40) && !inside(w - 40));
}
