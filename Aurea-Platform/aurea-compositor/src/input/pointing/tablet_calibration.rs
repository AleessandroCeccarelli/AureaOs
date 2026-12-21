// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Validated, per-device absolute-coordinate calibration for pen tablets.

use std::collections::HashMap;

use aurea_desktop_api::input::InputDeviceId;

/// Clockwise rotation applied after selecting the active tablet area.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum TabletRotation {
    #[default]
    Deg0,
    Deg90,
    Deg180,
    Deg270,
}

/// Whether the active tablet area is stretched or cropped to match the output.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum TabletAspectMode {
    #[default]
    Stretch,
    Preserve,
}

/// Normalized active area and coordinate transform for one physical tablet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TabletCalibration {
    active_area: [f64; 4],
    rotation: TabletRotation,
    aspect_mode: TabletAspectMode,
    device_aspect_ratio: f64,
}

impl Default for TabletCalibration {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl TabletCalibration {
    pub const IDENTITY: Self = Self {
        active_area: [0.0, 0.0, 1.0, 1.0],
        rotation: TabletRotation::Deg0,
        aspect_mode: TabletAspectMode::Stretch,
        device_aspect_ratio: 1.0,
    };

    /// Creates a profile after validating its normalized area and physical ratio.
    pub fn new(
        active_area: [f64; 4],
        rotation: TabletRotation,
        aspect_mode: TabletAspectMode,
        device_aspect_ratio: f64,
    ) -> Result<Self, TabletCalibrationError> {
        if !active_area.iter().all(|value| value.is_finite()) || !device_aspect_ratio.is_finite() {
            return Err(TabletCalibrationError::NonFiniteValue);
        }

        let [x, y, width, height] = active_area;
        if x < 0.0
            || y < 0.0
            || width <= 0.0
            || height <= 0.0
            || x + width > 1.0
            || y + height > 1.0
        {
            return Err(TabletCalibrationError::ActiveAreaOutOfBounds);
        }
        if device_aspect_ratio <= 0.0 {
            return Err(TabletCalibrationError::InvalidDeviceAspectRatio);
        }

        Ok(Self {
            active_area,
            rotation,
            aspect_mode,
            device_aspect_ratio,
        })
    }

    pub fn active_area(self) -> [f64; 4] {
        self.active_area
    }
    pub fn rotation(self) -> TabletRotation {
        self.rotation
    }
    pub fn aspect_mode(self) -> TabletAspectMode {
        self.aspect_mode
    }
    pub fn device_aspect_ratio(self) -> f64 {
        self.device_aspect_ratio
    }

    /// Converts normalized device coordinates into normalized output coordinates.
    pub fn apply(self, x: f64, y: f64, output_aspect_ratio: f64) -> Option<(f64, f64)> {
        if !x.is_finite()
            || !y.is_finite()
            || !output_aspect_ratio.is_finite()
            || output_aspect_ratio <= 0.0
        {
            return None;
        }

        let [mut area_x, mut area_y, mut area_width, mut area_height] = self.active_area;
        if self.aspect_mode == TabletAspectMode::Preserve {
            let source_ratio = self.device_aspect_ratio * area_width / area_height;
            let target_ratio = match self.rotation {
                TabletRotation::Deg90 | TabletRotation::Deg270 => 1.0 / output_aspect_ratio,
                TabletRotation::Deg0 | TabletRotation::Deg180 => output_aspect_ratio,
            };
            // Profiles accept every finite positive aspect ratio, so guard the
            // derived geometry too: extreme but finite persisted values must
            // never turn the active area into zero-width/NaN coordinates.
            if !source_ratio.is_finite()
                || source_ratio <= 0.0
                || !target_ratio.is_finite()
                || target_ratio <= 0.0
            {
                return None;
            }
            if source_ratio > target_ratio {
                let next_width = area_height * target_ratio / self.device_aspect_ratio;
                if !next_width.is_finite() || next_width <= 0.0 || next_width > area_width {
                    return None;
                }
                area_x += (area_width - next_width) / 2.0;
                area_width = next_width;
            } else {
                let next_height = area_width * self.device_aspect_ratio / target_ratio;
                if !next_height.is_finite() || next_height <= 0.0 || next_height > area_height {
                    return None;
                }
                area_y += (area_height - next_height) / 2.0;
                area_height = next_height;
            }
        }

        let u = ((x.clamp(0.0, 1.0) - area_x) / area_width).clamp(0.0, 1.0);
        let v = ((y.clamp(0.0, 1.0) - area_y) / area_height).clamp(0.0, 1.0);
        Some(match self.rotation {
            TabletRotation::Deg0 => (u, v),
            TabletRotation::Deg90 => (1.0 - v, u),
            TabletRotation::Deg180 => (1.0 - u, 1.0 - v),
            TabletRotation::Deg270 => (v, 1.0 - u),
        })
    }
}

/// Validation errors for tablet calibration profiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabletCalibrationError {
    NonFiniteValue,
    ActiveAreaOutOfBounds,
    InvalidDeviceAspectRatio,
    UnknownDevice,
    PersistenceFailure,
}

/// Stores independent calibration profiles keyed by physical tablet ID.
#[derive(Debug, Clone, Default)]
pub struct TabletCalibrationMap {
    profiles: HashMap<InputDeviceId, TabletCalibration>,
}

impl TabletCalibrationMap {
    pub fn set(&mut self, device: InputDeviceId, profile: TabletCalibration) {
        self.profiles.insert(device, profile);
    }

    pub fn get(&self, device: InputDeviceId) -> TabletCalibration {
        self.profiles.get(&device).copied().unwrap_or_default()
    }

    pub fn remove_device(&mut self, device: InputDeviceId) -> bool {
        self.profiles.remove(&device).is_some()
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/input/pointing/tablet_calibration_tests.rs"]
mod tests;
