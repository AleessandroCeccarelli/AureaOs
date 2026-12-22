// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Compatibility exports for the hardware-neutral touchscreen calibration service.

pub use aurea_input::{TouchscreenCalibration, TouchscreenCalibrationError};
pub type TouchscreenCalibrationMap = aurea_input::TouchscreenCalibrationManager;

#[cfg(test)]
#[path = "../../../tests/unit/input/pointing/touchscreen_calibration_tests.rs"]
mod tests;
