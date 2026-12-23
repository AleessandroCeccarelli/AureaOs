// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Compositor-facing lifecycle for guided touchscreen calibration sessions.

use super::AureaCompositor;
use aurea_desktop_api::input::InputDeviceProvider;
use smithay::backend::input::TouchSlot;
use crate::input::pointing::{
    TouchscreenCalibration, TouchscreenCalibrationSessionError,
    TOUCHSCREEN_CALIBRATION_TARGETS,
};

impl AureaCompositor {
    /// Begins a provisional guided calibration for one connected touchscreen.
    pub fn begin_touchscreen_calibration(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
    ) -> Result<(), TouchscreenCalibrationSessionError> {
        let is_touchscreen = self
            .pointer_manager
            .devices()
            .device(device)
            .is_some_and(|descriptor| {
                descriptor.kind == aurea_desktop_api::input::InputDeviceKind::Touchscreen
            });
        if !is_touchscreen {
            return Err(TouchscreenCalibrationSessionError::UnknownDevice);
        }
        // Guided capture needs a live, unambiguous output coordinate space.
        // Do not start a session that cannot display its targets or normalize
        // raw samples against a known extent.
        if self.touchscreen_output(device).is_none()
            || self.touchscreen_extent(device).is_none()
        {
            return Err(TouchscreenCalibrationSessionError::UnknownDevice);
        }
        self.touchscreen_calibration_sessions.begin(device)
    }

    /// Returns the next normalized target position for the guided UI.
    pub fn touchscreen_calibration_target(
        &self,
        device: aurea_desktop_api::input::InputDeviceId,
    ) -> Result<Option<(f64, f64)>, TouchscreenCalibrationSessionError> {
        self.touchscreen_calibration_sessions.next_target(device)
    }

    /// Adds one normalized physical measurement to the provisional session.
    pub fn record_touchscreen_calibration_sample(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
        measured_x: f64,
        measured_y: f64,
    ) -> Result<Option<TouchscreenCalibration>, TouchscreenCalibrationSessionError> {
        self.touchscreen_calibration_sessions
            .record(device, measured_x, measured_y)
    }

    /// Returns the accepted sample count for the active guided calibration.
    pub fn touchscreen_calibration_progress(
        &self,
        device: aurea_desktop_api::input::InputDeviceId,
    ) -> Result<usize, TouchscreenCalibrationSessionError> {
        self.touchscreen_calibration_sessions.progress(device)
    }

    /// Returns the candidate for a preview without activating it.
    pub fn preview_touchscreen_calibration(
        &self,
        device: aurea_desktop_api::input::InputDeviceId,
    ) -> Result<Option<TouchscreenCalibration>, TouchscreenCalibrationSessionError> {
        self.touchscreen_calibration_sessions.candidate(device)
    }

    /// Confirms a candidate through the existing validated persistent profile path.
    pub fn confirm_touchscreen_calibration(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
    ) -> Result<(), TouchscreenCalibrationSessionError> {
        let candidate = self
            .touchscreen_calibration_sessions
            .candidate(device)?
            .ok_or(TouchscreenCalibrationSessionError::NotReady)?;
        self.set_touchscreen_calibration(device, candidate.coefficients())
            .map_err(TouchscreenCalibrationSessionError::Fit)?;
        self.touchscreen_calibration_sessions.cancel(device);
        Ok(())
    }

    /// Cancels a provisional calibration and preserves the active profile.
    pub fn cancel_touchscreen_calibration(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
    ) -> bool {
        self.touchscreen_calibration_sessions.cancel(device)
    }

    /// Exposes the fixed target pattern to the renderer without duplicating it.
    pub fn touchscreen_calibration_targets() -> &'static [(f64, f64); 5] {
        &TOUCHSCREEN_CALIBRATION_TARGETS
    }
}
