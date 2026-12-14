// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! System-wide constraints applied to every backdrop request.

use super::surface::BackdropStyle;

/// Central policy shared by compositor-managed surfaces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BackdropPolicy {
    pub enabled: bool,
    pub reduced_transparency: bool,
    pub maximum_blur_radius_px: f32,
}

impl Default for BackdropPolicy {
    fn default() -> Self {
        Self {
            enabled: true,
            reduced_transparency: false,
            maximum_blur_radius_px: 48.0,
        }
    }
}

impl BackdropPolicy {
    /// Applies accessibility and performance limits before a style reaches a renderer.
    pub fn resolve(self, mut style: BackdropStyle) -> BackdropStyle {
        let maximum = if self.maximum_blur_radius_px.is_finite() {
            self.maximum_blur_radius_px.clamp(0.0, 48.0)
        } else {
            0.0
        };
        style.blur.radius_px = style.blur.radius_px.min(maximum);
        if !self.enabled || self.reduced_transparency {
            style.enabled = false;
            style.blur.radius_px = 0.0;
            style.saturation.percent = 100.0;
        }
        style
    }

    pub fn is_valid(self) -> bool {
        self.maximum_blur_radius_px.is_finite()
            && (0.0..=48.0).contains(&self.maximum_blur_radius_px)
    }
}
