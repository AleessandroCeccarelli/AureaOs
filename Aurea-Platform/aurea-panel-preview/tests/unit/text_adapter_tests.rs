// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Panel Preview
// Copyright (C) 2026 Alessandro Ceccarelli

use crate::text::PreviewFontBackend;

fn curated_font_available() -> bool {
    let root = std::env::var_os("AUREA_FONT_ROOT")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from("/usr/share/fonts/aureaos"));
    root.join("noto-sans/NotoSans-Variable.ttf").is_file()
}

#[test]
fn shared_text_engine_draws_latin_text_into_panel_rgba_target() {
    if !curated_font_available() {
        return;
    }
    let backend = PreviewFontBackend::load().unwrap();
    let mut pixels = vec![0_u8; 240 * 56 * 4];
    backend
        .draw(
            &mut pixels,
            (240, 56),
            "AureaOS",
            8,
            40,
            20.0,
            [255, 255, 255],
        )
        .unwrap();
    assert!(
        pixels.chunks_exact(4).any(|pixel| pixel[3] != 0),
        "the shared UI Paint engine must leave visible glyph coverage"
    );
}

#[test]
fn empty_text_does_not_change_the_panel_target() {
    if !curated_font_available() {
        return;
    }
    let backend = PreviewFontBackend::load().unwrap();
    let mut pixels = vec![0_u8; 8 * 8 * 4];
    pixels[0..4].copy_from_slice(&[10, 20, 30, 40]);
    let original = pixels.clone();
    backend
        .draw(
            &mut pixels,
            (8, 8),
            "",
            0,
            6,
            12.0,
            [255, 255, 255],
        )
        .unwrap();
    assert_eq!(pixels, original);
}

#[test]
fn invalid_preview_pixel_size_is_rejected() {
    if !curated_font_available() {
        return;
    }
    let backend = PreviewFontBackend::load().unwrap();
    let mut pixels = vec![0_u8; 8 * 8 * 4];
    assert!(
        backend
            .draw(
                &mut pixels,
                (8, 8),
                "A",
                0,
                6,
                f32::NAN,
                [255, 255, 255],
            )
            .is_err()
    );
}
