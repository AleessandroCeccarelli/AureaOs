// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Panel Preview
// Copyright (C) 2026 Alessandro Ceccarelli

use super::blend_mask;

#[test]
fn glyph_mask_blends_as_premultiplied_rgba_and_clips_at_edges() {
    let mut pixels = vec![0_u8; 2 * 2 * 4];
    blend_mask(
        &mut pixels,
        (2, 2),
        &[255, 128, 64, 0],
        (2, 2),
        (-1, 0),
        [200, 100, 50],
    );
    assert_eq!(&pixels[0..4], &[100, 50, 25, 128]);
    assert_eq!(&pixels[4..8], &[0, 0, 0, 0]);
    assert_eq!(&pixels[8..12], &[0, 0, 0, 0]);
    assert_eq!(&pixels[12..16], &[0, 0, 0, 0]);
}

#[test]
fn glyph_mask_composites_over_existing_premultiplied_pixels() {
    let mut pixels = vec![20, 10, 5, 64];
    blend_mask(&mut pixels, (1, 1), &[128], (1, 1), (0, 0), [200, 100, 50]);
    assert_eq!(pixels, vec![110, 55, 27, 160]);
}
