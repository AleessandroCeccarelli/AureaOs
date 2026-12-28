// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! What the compositor publishes about one output.

use super::{
    limits::MAX_OUTPUT_TEXT_BYTES, scale::OUTPUT_SCALE_DENOMINATOR,
    transform::WaylandOutputTransform,
};

/// Stable key of an output for as long as it is connected. The compositor
/// chooses it (for example from the display id); it is never sent to clients.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WaylandOutputId(pub u64);

/// The pixel mode an output currently runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WaylandOutputMode {
    pub width_px: u32,
    pub height_px: u32,
    pub refresh_millihz: u32,
}

/// Everything the Wayland layer needs to describe one output.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WaylandOutputDescription {
    pub id: WaylandOutputId,
    /// Connector-style name, unique among outputs (`DP-1`, `eDP-1`).
    pub name: String,
    /// Human-readable text (`Lenovo 330-15AST panel`).
    pub description: String,
    pub make: String,
    pub model: String,
    /// Zero when the size is unknown.
    pub physical_width_mm: u32,
    pub physical_height_mm: u32,
    /// Top-left corner in the compositor's logical space.
    pub position: (i32, i32),
    pub mode: WaylandOutputMode,
    /// Scale in 120ths: 120 is 100%, 180 is 150%. Range 120 to 480.
    pub scale_120: u32,
    pub transform: WaylandOutputTransform,
}

/// Why a description was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutputDescriptionError {
    EmptyName,
    TextTooLong,
    ControlCharacter,
    EmptyMode,
    ScaleOutOfRange,
}

impl WaylandOutputDescription {
    pub fn validate(&self) -> Result<(), OutputDescriptionError> {
        if self.name.is_empty() {
            return Err(OutputDescriptionError::EmptyName);
        }
        for text in [&self.name, &self.description, &self.make, &self.model] {
            if text.len() > MAX_OUTPUT_TEXT_BYTES {
                return Err(OutputDescriptionError::TextTooLong);
            }
            if text.chars().any(char::is_control) {
                return Err(OutputDescriptionError::ControlCharacter);
            }
        }
        let mode = self.mode;
        if mode.width_px == 0 || mode.height_px == 0 || mode.refresh_millihz == 0 {
            return Err(OutputDescriptionError::EmptyMode);
        }
        if !(OUTPUT_SCALE_DENOMINATOR..=OUTPUT_SCALE_DENOMINATOR * 4).contains(&self.scale_120) {
            return Err(OutputDescriptionError::ScaleOutOfRange);
        }
        Ok(())
    }
}
