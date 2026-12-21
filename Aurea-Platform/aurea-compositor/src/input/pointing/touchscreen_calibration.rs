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

    /// Fits an affine transform from measured normalized touch points to
    /// their intended normalized panel positions using least squares.
    ///
    /// Each tuple is (measured_x, measured_y, target_x, target_y). Three
    /// non-collinear points are the mathematical minimum; additional points
    /// reduce measurement noise. The caller should collect a balanced target
    /// pattern (corners and centre) and keep the result provisional until the
    /// user confirms it.
    pub fn fit_from_samples(
        samples: &[(f64, f64, f64, f64)],
    ) -> Result<Self, TouchscreenCalibrationError> {
        if samples.len() < 3 {
            return Err(TouchscreenCalibrationError::InsufficientSamples);
        }
        if samples.iter().any(|(x, y, tx, ty)| {
            !x.is_finite()
                || !y.is_finite()
                || !tx.is_finite()
                || !ty.is_finite()
                || !(0.0..=1.0).contains(x)
                || !(0.0..=1.0).contains(y)
                || !(0.0..=1.0).contains(tx)
                || !(0.0..=1.0).contains(ty)
        }) {
            return Err(TouchscreenCalibrationError::InvalidSample);
        }

        // Normal equations for the shared design matrix [x, y, 1].
        let mut normal = [[0.0_f64; 3]; 3];
        let mut target_x = [0.0_f64; 3];
        let mut target_y = [0.0_f64; 3];
        for &(x, y, tx, ty) in samples {
            let row = [x, y, 1.0];
            for i in 0..3 {
                target_x[i] += row[i] * tx;
                target_y[i] += row[i] * ty;
                for j in 0..3 {
                    normal[i][j] += row[i] * row[j];
                }
            }
        }

        let solve = |mut matrix: [[f64; 3]; 3], mut rhs: [f64; 3]| {
            for pivot in 0..3 {
                let best = (pivot..3).max_by(|&a, &b| {
                    matrix[a][pivot].abs().total_cmp(&matrix[b][pivot].abs())
                })?;
                if matrix[best][pivot].abs() < 1.0e-10 {
                    return None;
                }
                matrix.swap(pivot, best);
                rhs.swap(pivot, best);
                let divisor = matrix[pivot][pivot];
                for column in pivot..3 {
                    matrix[pivot][column] /= divisor;
                }
                rhs[pivot] /= divisor;
                for row in 0..3 {
                    if row == pivot {
                        continue;
                    }
                    let factor = matrix[row][pivot];
                    for column in pivot..3 {
                        matrix[row][column] -= factor * matrix[pivot][column];
                    }
                    rhs[row] -= factor * rhs[pivot];
                }
            }
            rhs.iter().all(|value| value.is_finite()).then_some(rhs)
        };

        let x = solve(normal, target_x).ok_or(TouchscreenCalibrationError::SingularTransform)?;
        let y = solve(normal, target_y).ok_or(TouchscreenCalibrationError::SingularTransform)?;
        Self::new([x[0], x[1], x[2], y[0], y[1], y[2]])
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
    InsufficientSamples,
    InvalidSample,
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
