// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal native Wayland host
// Copyright (C) 2026 Alessandro Ceccarelli

//! Integer buffer scale of the window.
//!
//! `wp_fractional_scale_v1` states the exact scale in 120ths (1.25 is 150).
//! The terminal renders at the next whole number and a viewport maps that
//! buffer onto the logical surface, so the compositor only ever scales down
//! and text never turns blurry on a 1.25x or 1.5x screen.
//!
//! Without it, a compositor that speaks `wl_surface` v6 states an integer
//! scale directly (`preferred_buffer_scale`). Older ones only say which
//! outputs the surface is on, and each output states its own scale; the
//! highest one wins so text stays sharp on the sharpest screen the window
//! touches.

use std::collections::{HashMap, HashSet};

/// `wp_fractional_scale_v1` expresses scales as numerators over 120.
const FRACTIONAL_DENOMINATOR: u32 = 120;

#[derive(Debug, Default)]
pub struct ScaleTracker {
    output_scales: HashMap<u32, i32>,
    entered: HashSet<u32>,
    preferred: Option<i32>,
    fractional_120: Option<u32>,
}

impl ScaleTracker {
    pub fn set_output_scale(&mut self, output: u32, scale: i32) {
        self.output_scales.insert(output, scale);
    }

    pub fn remove_output(&mut self, output: u32) {
        self.output_scales.remove(&output);
        self.entered.remove(&output);
    }

    pub fn enter(&mut self, output: u32) {
        self.entered.insert(output);
    }

    pub fn leave(&mut self, output: u32) {
        self.entered.remove(&output);
    }

    pub fn set_preferred(&mut self, factor: i32) {
        self.preferred = Some(factor);
    }

    /// The exact scale from `wp_fractional_scale_v1`, in 120ths.
    pub fn set_fractional(&mut self, scale_120: u32) {
        self.fractional_120 = Some(scale_120);
    }

    /// The integer scale to render at; never below 1. A fractional scale is
    /// rounded up, which is what keeps the compositor's resampling a
    /// downscale.
    pub fn current(&self) -> u32 {
        if let Some(scale_120) = self.fractional_120.filter(|scale| *scale > 0) {
            return scale_120.div_ceil(FRACTIONAL_DENOMINATOR).max(1);
        }
        let from_outputs = self
            .entered
            .iter()
            .filter_map(|output| self.output_scales.get(output))
            .copied()
            .max();
        self.preferred
            .filter(|factor| *factor > 0)
            .or(from_outputs)
            .unwrap_or(1)
            .max(1) as u32
    }
}

#[cfg(test)]
#[path = "../../tests/unit/host_scale_tests.rs"]
mod tests;
