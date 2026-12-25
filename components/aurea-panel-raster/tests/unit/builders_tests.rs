// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Panel Raster
// Copyright (C) 2026 Alessandro Ceccarelli

use std::sync::{Arc, Mutex};

use aurea_desktop_api::appearance::ColorScheme;
use aurea_desktop_api::desktop_interaction::quick_tiles_layout::{
    REFERENCE_HEIGHT, REFERENCE_WIDTH,
};
use aurea_desktop_api::desktop_interaction::{QuickSlidersSnapshot, QuickTilesSnapshot};
use aurea_human_interfaces::localization::Locale;

use crate::{PanelStyle, TextPainter, TextRun, quick_settings_surface};

#[derive(Default)]
struct Recorder(Mutex<Vec<(String, f32)>>);

impl TextPainter for Recorder {
    fn draw(&self, _: &mut [u8], _: (usize, usize), run: &TextRun<'_>) -> Result<(), String> {
        self.0
            .lock()
            .unwrap()
            .push((run.text.to_string(), run.pixel_size));
        Ok(())
    }
}

fn style(recorder: &Arc<Recorder>, scale: usize) -> PanelStyle {
    PanelStyle {
        painter: recorder.clone(),
        raster_scale: scale,
        scheme: ColorScheme::Dark,
        locale: Locale::EnglishUnitedStates,
    }
}

#[test]
fn quick_settings_raster_grows_with_the_scale_and_keeps_the_aspect() {
    for scale in [2usize, 4] {
        let recorder = Arc::new(Recorder::default());
        let surface = quick_settings_surface(
            &style(&recorder, scale),
            QuickTilesSnapshot::default(),
            QuickSlidersSnapshot::default(),
        )
        .expect("surface");
        assert_eq!(surface.width(), REFERENCE_WIDTH as u32 * scale as u32);
        assert_eq!(surface.height(), REFERENCE_HEIGHT as u32 * scale as u32);
    }
}

#[test]
fn glyph_pixel_size_scales_with_the_raster() {
    let sizes = |scale| {
        let recorder = Arc::new(Recorder::default());
        quick_settings_surface(
            &style(&recorder, scale),
            QuickTilesSnapshot::default(),
            QuickSlidersSnapshot::default(),
        )
        .unwrap();
        let sizes: Vec<f32> = recorder.0.lock().unwrap().iter().map(|(_, s)| *s).collect();
        sizes
    };
    let (low, high) = (sizes(2), sizes(4));
    assert!(!low.is_empty());
    assert_eq!(low.len(), high.len());
    for (a, b) in low.iter().zip(&high) {
        assert!((b - a * 2.0).abs() < 0.01);
    }
}

/// Paints a 10-pixel-wide, 4-pixel-tall box per character, starting at the
/// run's origin; measures itself by drawing, like the real painters.
struct BoxPainter;

impl TextPainter for BoxPainter {
    fn draw(
        &self,
        pixels: &mut [u8],
        (width, height): (usize, usize),
        run: &TextRun<'_>,
    ) -> Result<(), String> {
        let columns = run.text.chars().count() * 10;
        for y in 0..4_usize.min(height) {
            for column in 0..columns {
                let x = run.origin_x + column as i32;
                if x >= 0 && (x as usize) < width {
                    pixels[(y * width + x as usize) * 4 + 3] = 255;
                }
            }
        }
        Ok(())
    }

    fn measure(&self, text: &str, pixel_size: f32) -> Option<crate::InkExtent> {
        crate::ink_extent(self, text, pixel_size)
    }
}

#[test]
fn ink_extent_measures_what_the_painter_draws() {
    let extent = crate::ink_extent(&BoxPainter, "abcd", 12.0).expect("extent");
    assert_eq!(extent.left, 0.0);
    assert_eq!(extent.width, 40.0);
    assert!(crate::ink_extent(&BoxPainter, "", 12.0).is_none());
}

#[test]
fn centered_text_sits_in_the_middle_of_its_box() {
    let style = PanelStyle {
        painter: Arc::new(BoxPainter),
        raster_scale: 2,
        scheme: ColorScheme::Dark,
        locale: Locale::EnglishUnitedStates,
    };
    let mut canvas = style.canvas(100.0, 20.0).expect("canvas");
    // 4 characters at 10 device pixels each = 20 logical units at scale 2.
    canvas
        .text_centered("abcd", (0.0, 100.0), 10.0, 12.0, [255, 255, 255])
        .expect("text");
    let surface = canvas.finish().expect("surface");
    let width = surface.width() as usize;
    let alpha = |x: usize| surface.pixels()[x * 4 + 3];
    // Ink spans logical 40..60, i.e. device pixels 80..120.
    assert_eq!(alpha(79), 0);
    assert_eq!(alpha(80), 255);
    assert_eq!(alpha(119), 255);
    assert_eq!(alpha(120), 0);
    assert_eq!(width, 200);
}
