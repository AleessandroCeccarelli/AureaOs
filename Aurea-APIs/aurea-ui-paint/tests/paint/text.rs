// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — UI Paint
// Copyright (C) 2026 Alessandro Ceccarelli

use std::sync::Arc;

use aurea_font_services::{
    CatalogGeneration, FontCatalogBuilder, FontEmojiSupport, FontFaceId, FontFaceInfo,
    FontFaceStyle, FontWeight,
};
use aurea_ui_paint::{Canvas, Color, TextError, TextFace, TextRunManager};

use crate::support::{blank, system_font};

fn run_manager(size: f32) -> Option<TextRunManager> {
    let bytes = system_font()?;
    let info = FontFaceInfo {
        id: FontFaceId(1),
        family: "Aurea Test Sans".to_owned(),
        style_name: "Regular".to_owned(),
        style: FontFaceStyle::Normal,
        weight: FontWeight(400),
        emoji_support: FontEmojiSupport::Unspecified,
        source_id: "test/aurea-test-sans.ttf".to_owned(),
        upstream_url: None,
        license_id: None,
        license_path: None,
        variation_axes: Vec::new(),
        face_index: 0,
    };
    let mut builder = FontCatalogBuilder::new(CatalogGeneration(1));
    builder
        .add_face(info, Arc::<[u8]>::from(bytes), true)
        .ok()?;
    let catalog = Arc::new(builder.build().ok()?);
    TextRunManager::new(catalog, size).ok()
}

fn face(size: f32) -> Option<TextFace> {
    TextFace::from_bytes(system_font()?, 0, size).ok()
}

/// Number of device pixels that carry any ink.
fn ink(buffer: &[u8]) -> usize {
    buffer.chunks(4).filter(|pixel| pixel[3] > 0).count()
}

#[test]
fn bad_sizes_and_bad_fonts_are_refused() {
    assert_eq!(
        TextFace::from_bytes(vec![0; 64], 0, 12.0).err(),
        Some(TextError::InvalidFont)
    );
    let Some(font) = system_font() else { return };
    for size in [0.0, -3.0, f32::NAN, f32::INFINITY, 10_000.0] {
        assert_eq!(
            TextFace::from_bytes(font.clone(), 0, size).err(),
            Some(TextError::InvalidSize)
        );
    }
}

#[test]
fn text_has_a_width_that_grows_with_it_and_with_the_size() {
    let (Some(small), Some(large)) = (face(12.0), face(24.0)) else {
        return;
    };
    assert_eq!(small.measure(""), 0.0);
    assert!(small.measure("ab") > small.measure("a"));
    let ratio = large.measure("Conspectus") / small.measure("Conspectus");
    assert!(
        (1.9..=2.1).contains(&ratio),
        "twice the size is twice the width: {ratio}"
    );
    assert!(small.ascent() > 0.0 && small.line_height() > small.ascent());
}

#[test]
fn text_that_is_too_long_is_shortened_with_an_ellipsis() {
    let Some(face) = face(14.0) else { return };
    let text = "A rather long document title.pdf";
    assert_eq!(face.fit(text, 10_000.0), text);
    let fitted = face.fit(text, 80.0);
    assert!(fitted.ends_with('…'));
    assert!(face.measure(&fitted) <= 80.0);
    assert!(fitted.len() < text.len());
    assert_eq!(face.fit(text, 0.5), "", "nothing fits in half a pixel");
}

#[test]
fn fitting_text_never_splits_an_emoji_grapheme_cluster() {
    let Some(face) = face(14.0) else { return };
    let text = "A👩‍💻B";
    let fitted = face.fit(text, face.measure("A") + 0.1);
    assert!(!fitted.contains("👩") || fitted.contains("👩‍💻"));
}

#[test]
fn shared_text_run_manager_measures_and_draws_from_the_catalog() {
    let Some(mut manager) = run_manager(18.0) else {
        return;
    };
    assert!(manager.measure("AureaOS").unwrap() > 0.0);

    let mut buffer = blank(180, 48);
    let mut canvas = Canvas::new(&mut buffer, 180, 48, 1).unwrap();
    manager
        .draw(
            &mut canvas,
            4.0,
            32.0,
            "AureaOS 👩‍💻",
            Color::rgb(255, 255, 255),
        )
        .unwrap();
    assert!(ink(&buffer) > 40);
}

#[test]
fn shared_run_manager_fit_never_splits_emoji_graphemes() {
    let Some(mut manager) = run_manager(14.0) else {
        return;
    };
    let fitted = manager.fit("A👩‍💻B", 20.0).unwrap();
    assert!(
        !fitted.contains("👩") || fitted.contains("👩‍💻"),
        "fitted output must not retain only part of the emoji cluster: {fitted}"
    );
}

#[test]
fn drawn_text_puts_ink_on_the_canvas_above_the_baseline() {
    let Some(mut face) = face(20.0) else { return };
    let mut buffer = blank(120, 40);
    let mut canvas = Canvas::new(&mut buffer, 120, 40, 1).unwrap();
    face.draw(&mut canvas, 4.0, 28.0, "Hi", Color::rgb(255, 255, 255));
    assert!(ink(&buffer) > 40, "the letters leave a mark");
    // Capital letters sit above the baseline: the row below stays empty.
    let below = &buffer[(31 * 120 * 4) as usize..];
    assert_eq!(ink(below), 0);
}

#[test]
fn text_is_drawn_at_the_scale_of_the_canvas() {
    let Some(mut face) = face(16.0) else { return };
    let mut one = blank(100, 30);
    let mut two = blank(200, 60);
    face.draw(
        &mut Canvas::new(&mut one, 100, 30, 1).unwrap(),
        2.0,
        20.0,
        "Text",
        Color::rgb(255, 255, 255),
    );
    face.draw(
        &mut Canvas::new(&mut two, 200, 60, 2).unwrap(),
        2.0,
        20.0,
        "Text",
        Color::rgb(255, 255, 255),
    );
    let ratio = ink(&two) as f32 / ink(&one) as f32;
    assert!(
        (3.0..=5.0).contains(&ratio),
        "four times the pixels at twice the scale: {ratio}"
    );
}

#[test]
fn text_outside_the_surface_or_empty_is_harmless() {
    let Some(mut face) = face(20.0) else { return };
    let mut buffer = blank(30, 30);
    let mut canvas = Canvas::new(&mut buffer, 30, 30, 1).unwrap();
    face.draw(
        &mut canvas,
        -500.0,
        10.0,
        "offscreen",
        Color::rgb(255, 255, 255),
    );
    face.draw(
        &mut canvas,
        500.0,
        10.0,
        "offscreen",
        Color::rgb(255, 255, 255),
    );
    face.draw(&mut canvas, 0.0, 10.0, "", Color::rgb(255, 255, 255));
    assert_eq!(ink(&buffer), 0);
}

#[test]
fn without_installed_system_fonts_the_error_says_so() {
    // The sandbox has no AureaOS font directory.
    // SAFETY: the only test of this binary that touches the environment.
    unsafe { std::env::set_var("AUREA_FONT_ROOT", "/nonexistent/aurea-fonts") };
    assert_eq!(
        TextFace::system(14.0, None).err(),
        Some(TextError::NoSystemFont)
    );
}
