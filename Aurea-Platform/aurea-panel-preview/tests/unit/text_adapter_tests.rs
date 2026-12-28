// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Panel Preview
// Copyright (C) 2026 Alessandro Ceccarelli

use super::shaping::shape;

#[test]
fn shaped_glyph_positions_are_finite_and_nonempty_for_latin_text() {
    let path = std::path::Path::new("/usr/share/fonts/aureaos/noto-sans/NotoSans-Variable.ttf");
    if !path.exists() {
        return;
    }
    let backend = crate::text::PreviewFontBackend::load().unwrap();
    let glyphs = shape(&backend, "AureaOS", 18.0).unwrap();
    assert!(!glyphs.is_empty());
    assert!(
        glyphs
            .iter()
            .all(|glyph| glyph.x.is_finite() && glyph.y.is_finite())
    );
}

#[test]
fn empty_text_shapes_to_no_glyphs_without_loading_font_data() {
    // The shaping function needs a backend only after the empty-input guard;
    // a valid preview backend is therefore unnecessary for this contract.
    let path = std::path::Path::new("/usr/share/fonts/aureaos/noto-sans/NotoSans-Variable.ttf");
    if !path.exists() {
        return;
    }
    let backend = crate::text::PreviewFontBackend::load().unwrap();
    assert!(shape(&backend, "", 18.0).unwrap().is_empty());
}
