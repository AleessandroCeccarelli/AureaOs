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
