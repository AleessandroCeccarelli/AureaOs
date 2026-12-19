// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! touchscreen management operations for AureaCompositor.

use super::*;

impl AureaCompositor {
    pub fn sync_touchscreen_capability(&mut self) {
        let connected = self
            .pointer_manager
            .devices()
            .has_kind(aurea_desktop_api::input::InputDeviceKind::Touchscreen);

        if connected && self.touch.is_none() {
            self.touch = Some(self.seat.add_touch());
        } else if !connected && self.touch.is_some() {
            self.seat.remove_touch();
            self.touch = None;
        }
    }

    /// Assigns a touchscreen to an enabled physical display.
    ///
    /// Returns false when the target output is missing or disabled.
    pub fn assign_touchscreen_output(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
        output: OutputId,
    ) -> bool {
        if !self
            .pointer_manager
            .devices()
            .device(device)
            .is_some_and(|descriptor| {
                descriptor.kind == aurea_desktop_api::input::InputDeviceKind::Touchscreen
            })
            || !self
                .output_manager
                .registry()
                .get(output)
                .is_some_and(|display| display.is_enabled())
        {
            return false;
        }

        self.touchscreen_outputs.assign(device, output);
        true
    }

    /// Sets an affine calibration profile for a connected touchscreen.
    ///
    /// Profiles are session-scoped and keyed by the compositor's device ID.
    pub fn set_touchscreen_calibration(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
        coefficients: [f64; 6],
    ) -> Result<(), TouchscreenCalibrationError> {
        if !self
            .pointer_manager
            .devices()
            .device(device)
            .is_some_and(|descriptor| {
                descriptor.kind == aurea_desktop_api::input::InputDeviceKind::Touchscreen
            })
        {
            return Err(TouchscreenCalibrationError::UnknownDevice);
        }

        let calibration = TouchscreenCalibration::new(coefficients)?;
        let identity = self.pointer_manager.devices().device(device)
            .and_then(|descriptor| descriptor.persistent_id.as_deref())
            .ok_or(TouchscreenCalibrationError::UnstableDeviceIdentity)?;
        self.touchscreen_calibration_store.set(identity.to_owned(), calibration)
            .map_err(|error| {
                tracing::warn!(device_id = device.0, %error, "Unable to persist touchscreen calibration");
                TouchscreenCalibrationError::PersistenceUnavailable
            })?;
        self.touchscreen_calibrations.set(device, calibration);
        Ok(())
    }

    /// Resets one touchscreen to the identity calibration.
    pub fn reset_touchscreen_calibration(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
    ) -> bool {
        let identity = self.pointer_manager.devices().device(device)
            .and_then(|descriptor| descriptor.persistent_id.as_deref());
        let removed = self.touchscreen_calibrations.remove_device(device);
        if let Some(identity) = identity {
            if let Err(error) = self.touchscreen_calibration_store.remove(identity) {
                tracing::warn!(device_id = device.0, %error, "Unable to remove persisted touchscreen calibration");
                return false;
            }
        }
        removed
    }

    /// Removes an explicit touchscreen-to-display assignment.
    pub fn unassign_touchscreen_output(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
    ) -> bool {
        self.touchscreen_outputs.unassign(device)
    }

    /// Resolves a touchscreen against the currently enabled displays.
    ///
    /// Automatic routing is intentionally limited to single-monitor systems.
    pub fn touchscreen_output(
        &self,
        device: aurea_desktop_api::input::InputDeviceId,
    ) -> Option<OutputId> {
        let enabled = self
            .output_manager
            .registry()
            .iter()
            .filter(|output| output.is_enabled())
            .map(|output| output.id());

        self.touchscreen_outputs.resolve(device, enabled)
    }
}
