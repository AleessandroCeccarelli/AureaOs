// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal native Wayland host
// Copyright (C) 2026 Alessandro Ceccarelli

//! Integer buffer scale of the window.
//!
//! A compositor that speaks `wl_surface` v6 states the scale directly
//! (`preferred_buffer_scale`). Older ones only say which outputs the surface
//! is on, and each output states its own scale; the highest one wins so text
//! stays sharp on the sharpest screen the window touches.

use std::collections::{HashMap, HashSet};

#[derive(Debug, Default)]
pub struct ScaleTracker {
    output_scales: HashMap<u32, i32>,
    entered: HashSet<u32>,
    preferred: Option<i32>,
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

    /// The scale to render at; never below 1.
    pub fn current(&self) -> u32 {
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
