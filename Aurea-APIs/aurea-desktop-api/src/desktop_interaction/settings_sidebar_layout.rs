// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Geometry of the System Settings sidebar, in the 960 x 600 panel space.

use crate::desktop::DockPresentationRect;

use super::SettingsSection;

const FIRST_BASELINE: f32 = 112.0;
const STEP: f32 = 34.0;
const LEFT: f32 = 30.0;
const RIGHT: f32 = 256.0;

/// Text baseline of the `index`-th sidebar entry.
pub fn baseline(index: usize) -> f32 {
    FIRST_BASELINE + index as f32 * STEP
}

/// Highlight / hit rectangle of the `index`-th entry.
pub fn row_rect(index: usize) -> DockPresentationRect {
    DockPresentationRect {
        x: LEFT,
        y: baseline(index) - 22.0,
        width: RIGHT - LEFT,
        height: 30.0,
    }
}

/// The section under `point`, if any.
pub fn section_at(point: (f32, f32)) -> Option<SettingsSection> {
    SettingsSection::SIDEBAR_ORDER
        .iter()
        .enumerate()
        .find(|(index, _)| row_rect(*index).contains(point))
        .map(|(_, section)| *section)
}
