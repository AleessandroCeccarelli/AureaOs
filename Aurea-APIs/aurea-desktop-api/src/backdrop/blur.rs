// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Blur radius and quality request, expressed in logical pixels.

/// Quality/performance tier selected by the system policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum BackdropBlurQuality {
    /// Lowest-cost approximation suitable for constrained hardware.
    Performance,
    /// Balanced quality for ordinary panels and transient surfaces.
    #[default]
    Balanced,
    /// Higher quality for prominent system surfaces.
    Quality,
}

/// A blur request. A zero radius means that no backdrop sampling is required.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BackdropBlur {
    pub radius_px: f32,
    pub quality: BackdropBlurQuality,
}

impl Default for BackdropBlur {
    fn default() -> Self {
        Self {
            radius_px: 0.0,
            quality: BackdropBlurQuality::Balanced,
        }
    }
}

impl BackdropBlur {
    pub fn is_valid(self) -> bool {
        self.radius_px.is_finite() && (0.0..=48.0).contains(&self.radius_px)
    }

    pub const fn is_requested(self) -> bool {
        self.radius_px > 0.0
    }
}
