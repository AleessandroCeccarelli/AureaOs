// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Backdrop color saturation policy.

/// Saturation multiplier in percent; 100 leaves the sampled backdrop unchanged.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BackdropSaturation {
    pub percent: f32,
}

impl Default for BackdropSaturation {
    fn default() -> Self {
        Self { percent: 100.0 }
    }
}

impl BackdropSaturation {
    pub fn is_valid(self) -> bool {
        self.percent.is_finite() && (0.0..=200.0).contains(&self.percent)
    }
}
