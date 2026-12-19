// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Per-device affine calibration for absolute touchscreen coordinates.

use std::collections::HashMap;

use aurea_desktop_api::input::InputDeviceId;

/// Affine mapping from normalized device coordinates to normalized panel coordinates.
///
/// The coefficients represent:
/// x' = a*x + b*y + c
/// y' = d*x + e*y + f
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TouchscreenCalibration {
    coefficients: [f64; 6],
}

impl Default for TouchscreenCalibration {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl TouchscreenCalibration {
    /// Identity calibration leaves coordinates unchanged.
    pub const IDENTITY: Self = Self {
        coefficients: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0],
    };

    /// Builds a calibration after validating its coefficients and invertibility.
    pub fn new(coefficients: [f64; 6]) -> Result<Self, TouchscreenCalibrationError> {
        if !coefficients.iter().all(|value| value.is_finite()) {
            return Err(TouchscreenCalibrationError::NonFiniteCoefficient);
        }

        let determinant = coefficients[0] * coefficients[4] - coefficients[1] * coefficients[3];
        if !determinant.is_finite() || determinant.abs() < 1.0e-8 {
            return Err(TouchscreenCalibrationError::SingularTransform);
        }

        Ok(Self { coefficients })
    }

    /// Returns the six affine coefficients in row-major transform order.
    pub fn coefficients(self) -> [f64; 6] {
        self.coefficients
    }

    /// Maps a normalized point and clamps the result to the panel bounds.
    pub fn apply(self, x: f64, y: f64) -> Option<(f64, f64)> {
        if !x.is_finite() || !y.is_finite() {
            return None;
        }

        let [a, b, c, d, e, f] = self.coefficients;
        let mapped_x = a * x + b * y + c;
        let mapped_y = d * x + e * y + f;
        if !mapped_x.is_finite() || !mapped_y.is_finite() {
            return None;
        }

        Some((mapped_x.clamp(0.0, 1.0), mapped_y.clamp(0.0, 1.0)))
    }
}

/// Validation failures for touchscreen calibration profiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchscreenCalibrationError {
    NonFiniteCoefficient,
    SingularTransform,
    UnknownDevice,
    UnstableDeviceIdentity,
    PersistenceUnavailable,
}

/// Keeps calibration profiles isolated by physical touchscreen.
#[derive(Debug, Clone, Default)]
pub struct TouchscreenCalibrationMap {
    profiles: HashMap<InputDeviceId, TouchscreenCalibration>,
}

impl TouchscreenCalibrationMap {
    /// Stores a validated profile for one device.
    pub fn set(&mut self, device: InputDeviceId, calibration: TouchscreenCalibration) {
        self.profiles.insert(device, calibration);
    }

    /// Returns the configured profile, or identity when none is configured.
    pub fn get(&self, device: InputDeviceId) -> TouchscreenCalibration {
        self.profiles
            .get(&device)
            .copied()
            .unwrap_or(TouchscreenCalibration::IDENTITY)
    }

    /// Removes a disconnected device's profile.
    pub fn remove_device(&mut self, device: InputDeviceId) -> bool {
        self.profiles.remove(&device).is_some()
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/input/pointing/touchscreen_calibration_tests.rs"]
mod tests;
