// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Geometry of the Quick Settings sliders, in the panel's 256 x 160 reference
//! space (see `quick_tiles_layout`). Present sliders are stacked from the top
//! of the module area; an absent one leaves no gap. Drawing and pointer input
//! share these functions.

use crate::desktop::DockPresentationRect;

use super::quick_tiles_layout::MODULES_TOP;
use super::{QuickSlider, QuickSlidersSnapshot};

const ROW_HEIGHT: f32 = 24.0;
const ROW_GAP: f32 = 4.0;
const LEFT: f32 = 20.0;
const RIGHT: f32 = 236.0;
const ICON_SIZE: f32 = 16.0;
const TRACK_LEFT: f32 = 46.0;
/// Pixels of the track end kept clear for the knob's radius.
pub const KNOB_RADIUS: f32 = 6.0;

const fn rect(x: f32, y: f32, width: f32, height: f32) -> DockPresentationRect {
    DockPresentationRect {
        x,
        y,
        width,
        height,
    }
}

/// Top of each present slider's row, `None` for an absent slider.
fn row_tops(snapshot: &QuickSlidersSnapshot) -> [Option<f32>; 2] {
    let mut next = MODULES_TOP;
    QuickSlider::ALL.map(|slider| {
        snapshot.state(slider).map(|_| {
            let top = next;
            next += ROW_HEIGHT + ROW_GAP;
            top
        })
    })
}

fn index(slider: QuickSlider) -> usize {
    match slider {
        QuickSlider::Brightness => 0,
        QuickSlider::Volume => 1,
    }
}

/// The whole row of `slider`, `None` when it is absent.
pub fn row_rect(
    snapshot: &QuickSlidersSnapshot,
    slider: QuickSlider,
) -> Option<DockPresentationRect> {
    row_tops(snapshot)[index(slider)].map(|top| rect(LEFT, top, RIGHT - LEFT, ROW_HEIGHT))
}

/// The glyph at the start of the row (clicking the volume one mutes).
pub fn icon_rect(
    snapshot: &QuickSlidersSnapshot,
    slider: QuickSlider,
) -> Option<DockPresentationRect> {
    row_rect(snapshot, slider).map(|row| {
        rect(
            row.x + 4.0,
            row.y + (ROW_HEIGHT - ICON_SIZE) / 2.0,
            ICON_SIZE,
            ICON_SIZE,
        )
    })
}

/// Where the knob travels: from its leftmost to its rightmost centre.
pub fn track_span(snapshot: &QuickSlidersSnapshot, slider: QuickSlider) -> Option<(f32, f32, f32)> {
    row_rect(snapshot, slider).map(|row| {
        (
            TRACK_LEFT + KNOB_RADIUS,
            RIGHT - KNOB_RADIUS,
            row.y + ROW_HEIGHT / 2.0,
        )
    })
}

/// Level (0 to 100) for a horizontal reference-space position; clamped, so a
/// drag may leave the row and still pin the knob to either end.
pub fn percent_at(snapshot: &QuickSlidersSnapshot, slider: QuickSlider, x: f32) -> Option<u8> {
    let (start, end, _) = track_span(snapshot, slider)?;
    let fraction = ((x - start) / (end - start)).clamp(0.0, 1.0);
    Some((fraction * 100.0).round() as u8)
}

/// Knob centre x for `percent`.
pub fn knob_x(snapshot: &QuickSlidersSnapshot, slider: QuickSlider, percent: u8) -> Option<f32> {
    let (start, end, _) = track_span(snapshot, slider)?;
    Some(start + (end - start) * f32::from(percent.min(100)) / 100.0)
}

/// What a press at `point` (reference space) lands on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuickSliderHit {
    /// The track or knob: starts a drag.
    Track(QuickSlider),
    /// The volume glyph: toggles mute.
    MuteIcon,
}

pub fn hit_test(snapshot: &QuickSlidersSnapshot, point: (f32, f32)) -> Option<QuickSliderHit> {
    for slider in QuickSlider::ALL {
        let Some(row) = row_rect(snapshot, slider) else {
            continue;
        };
        if !row.contains(point) {
            continue;
        }
        if slider == QuickSlider::Volume
            && icon_rect(snapshot, slider).is_some_and(|icon| icon.contains(point))
        {
            return Some(QuickSliderHit::MuteIcon);
        }
        if point.0 >= TRACK_LEFT {
            return Some(QuickSliderHit::Track(slider));
        }
    }
    None
}
