// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Tracks and knobs of the Quick Settings brightness and volume sliders. The
//! glyphs at the start of each row are Fluent symbols drawn by the GPU pass
//! (`artwork/quick_sliders.rs`). Rectangles come from
//! `aurea_desktop_api::desktop_interaction::quick_sliders_layout`, the same
//! ones pointer input uses.

use aurea_desktop_api::desktop_interaction::quick_sliders_layout::{
    KNOB_RADIUS, knob_x, track_span,
};
use aurea_desktop_api::desktop_interaction::{QuickSlider, QuickSlidersSnapshot};

use super::*;

const TRACK_HEIGHT: usize = 4;

pub(super) fn draw_quick_sliders(
    pixels: &mut [u8],
    theme: DesktopTheme,
    sliders: QuickSlidersSnapshot,
) -> Result<(), String> {
    let rail = semantic_rgba(theme, SemanticColorRole::SubtleBorder);
    let accent = semantic_rgba(theme, SemanticColorRole::PrimaryAccent);
    let muted = semantic_rgba(theme, SemanticColorRole::SecondaryText);
    for slider in QuickSlider::ALL {
        let (Some(state), Some((start, end, y)), Some(knob)) = (
            sliders.state(slider),
            track_span(&sliders, slider),
            sliders
                .state(slider)
                .and_then(|state| knob_x(&sliders, slider, state.percent)),
        ) else {
            continue;
        };
        let (left, right) = ((start - KNOB_RADIUS) as usize, (end + KNOB_RADIUS) as usize);
        let top = y as usize - TRACK_HEIGHT / 2;
        fill_rounded_panel_rect(pixels, left, top, right, top + TRACK_HEIGHT, 2, rail);
        let fill = if state.muted { muted } else { accent };
        fill_rounded_panel_rect(
            pixels,
            left,
            top,
            knob as usize,
            top + TRACK_HEIGHT,
            2,
            fill,
        );
        // The knob: a white disc with an accent ring so it reads on both themes.
        let (cx, cy, r) = (knob as usize, y as usize, KNOB_RADIUS as usize);
        fill_rounded_panel_rect(pixels, cx - r, cy - r, cx + r, cy + r, r, fill);
        fill_rounded_panel_rect(
            pixels,
            cx - r + 2,
            cy - r + 2,
            cx + r - 2,
            cy + r - 2,
            r - 2,
            [255, 255, 255, 255],
        );
    }
    Ok(())
}
