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

        let touchscreen_key = self
            .pointer_manager
            .devices()
            .device(device)
            .and_then(|descriptor| descriptor.persistent_id.clone());
        let monitor_key = self.display_unit_keys.get(&output).cloned();

        // Persist only when both sides have stable physical identities. If
        // either identity is unavailable, retain a session-only assignment and
        // remove any older durable preference so it cannot unexpectedly return.
        if let Some(touchscreen_key) = touchscreen_key {
            let persistence = if let Some(monitor_key) = monitor_key {
                self.touchscreen_output_store
                    .set(touchscreen_key, monitor_key)
            } else {
                self.touchscreen_output_store
                    .remove(&touchscreen_key)
                    .map(|_| ())
            };
            if let Err(error) = persistence {
                tracing::warn!(device_id = device.0, %error,
                    "Unable to persist touchscreen-to-monitor assignment");
                return false;
            }
        }

        // Changing the physical display invalidates any provisional
        // measurements collected in the previous coordinate space.
        self.touchscreen_calibration_sessions.cancel(device);
        self.touchscreen_outputs.assign(device, output);
        true
    }

    /// Reconciles saved touchscreen assignments against the live DRM identity registry.
    ///
    /// Only an exact, unique serial-qualified match is restored. Ambiguous,
    /// model-only, and disconnected targets remain suspended for manual review.
    #[cfg(feature = "drm")]
    pub fn sync_display_identity_registry(
        &mut self,
        registry: &crate::drm::identity_registry::DrmDisplayIdentityRegistry,
    ) {
        use crate::drm::identity_registry::PersistentDisplayLookup;

        let identities = registry.persistent_output_keys();
        let mut counts = std::collections::HashMap::<String, usize>::new();
        for (_, key) in &identities {
            *counts.entry(key.clone()).or_default() += 1;
        }
        self.display_unit_keys = identities
            .into_iter()
            .filter(|(_, key)| counts.get(key) == Some(&1))
            .collect();

        let connected = self
            .pointer_manager
            .devices()
            .devices()
            .into_iter()
            .filter(|descriptor| {
                descriptor.kind == aurea_desktop_api::input::InputDeviceKind::Touchscreen
            })
            .filter_map(|descriptor| {
                descriptor
                    .persistent_id
                    .map(|identity| (descriptor.id, identity))
            })
            .collect::<Vec<_>>();

        for (device, identity) in connected {
            let Some(monitor_key) = self.touchscreen_output_store.get(&identity) else {
                continue;
            };

            match registry.resolve_persistent_unit_key(monitor_key) {
                PersistentDisplayLookup::Unique(output)
                    if self
                        .output_manager
                        .registry()
                        .get(output)
                        .is_some_and(|display| display.is_enabled()) =>
                {
                    self.touchscreen_outputs.assign(device, output);
                }
                PersistentDisplayLookup::Unique(_)
                | PersistentDisplayLookup::NotFound
                | PersistentDisplayLookup::Ambiguous
                | PersistentDisplayLookup::NeedsReview => {
                    // Preserve the saved preference, but never redirect a
                    // touchscreen when the physical monitor cannot be proven.
                    self.touchscreen_outputs.suspend(device);
                }
            }
        }
    }

    /// Sets an affine calibration profile for a connected touchscreen.
    ///
    /// Profiles are persisted by stable physical-device identity; runtime IDs are never stored.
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
        let identity = self
            .pointer_manager
            .devices()
            .device(device)
            .and_then(|descriptor| descriptor.persistent_id.clone())
            .ok_or(TouchscreenCalibrationError::UnstableDeviceIdentity)?;
        self.touchscreen_calibration_store.set(identity, calibration)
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
        let Some(descriptor) = self.pointer_manager.devices().device(device) else {
            return false;
        };
        if descriptor.kind != aurea_desktop_api::input::InputDeviceKind::Touchscreen {
            return false;
        }
        let identity = descriptor.persistent_id;
        if let Some(identity) = identity
            && let Err(error) = self.touchscreen_calibration_store.remove(&identity)
        {
            tracing::warn!(device_id = device.0, %error, "Unable to remove persisted touchscreen calibration");
            return false;
        }
        // Reset also closes any provisional session so a later confirmation
        // cannot unexpectedly restore the profile that was just removed.
        self.touchscreen_calibration_sessions.cancel(device);
        // Reset is idempotent: a valid touchscreen already using the
        // identity transform is successfully reset even when no override
        // profile existed in the runtime map.
        self.touchscreen_calibrations.remove_device(device);
        true
    }

    /// Removes an explicit touchscreen-to-display assignment.
    pub fn unassign_touchscreen_output(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
    ) -> bool {
        let Some(descriptor) = self.pointer_manager.devices().device(device) else {
            return false;
        };
        if descriptor.kind != aurea_desktop_api::input::InputDeviceKind::Touchscreen {
            return false;
        }
        let identity = descriptor.persistent_id;
        if let Some(identity) = identity
            && let Err(error) = self.touchscreen_output_store.remove(&identity)
        {
            tracing::warn!(device_id = device.0, %error,
                "Unable to remove persisted touchscreen-to-monitor assignment");
            return false;
        }
        self.touchscreen_calibration_sessions.cancel(device);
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
