// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

/// Smallest zoom factor (5 %).
pub const MIN_ZOOM: f32 = 0.05;
/// Largest zoom factor (800 %).
pub const MAX_ZOOM: f32 = 8.0;

/// Steps used by zoom in / zoom out, like the stops of a zoom slider.
const STEPS: [f32; 17] = [
    0.05, 0.10, 0.25, 0.33, 0.50, 0.67, 0.75, 1.0, 1.25, 1.5, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0,
];

/// How the page is scaled in the window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ZoomMode {
    /// Whole page visible (the default).
    FitPage,
    /// Page as wide as the window.
    FitWidth,
    /// One page pixel per screen pixel.
    ActualSize,
    /// A fixed factor, clamped to `MIN_ZOOM..=MAX_ZOOM`.
    Factor(f32),
}

impl ZoomMode {
    pub(crate) fn clamped(factor: f32) -> Self {
        if factor.is_finite() {
            Self::Factor(factor.clamp(MIN_ZOOM, MAX_ZOOM))
        } else {
            Self::ActualSize
        }
    }

    /// The next larger step above `current`, or `current` at the maximum.
    pub(crate) fn step_in(current: f32) -> f32 {
        STEPS
            .iter()
            .copied()
            .find(|step| *step > current + 1e-4)
            .unwrap_or(MAX_ZOOM)
    }

    /// The next smaller step below `current`, or `current` at the minimum.
    pub(crate) fn step_out(current: f32) -> f32 {
        STEPS
            .iter()
            .rev()
            .copied()
            .find(|step| *step < current - 1e-4)
            .unwrap_or(MIN_ZOOM)
    }
}
