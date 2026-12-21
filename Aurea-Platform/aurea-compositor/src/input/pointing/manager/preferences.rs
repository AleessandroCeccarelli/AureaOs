// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! preferences operations for pointing devices.

use super::*;

impl PointerManager {
    /// Records scroll axes and high-resolution increments observed from libinput.
    pub fn record_observed_scroll_capabilities(
        &self,
        device: InputDeviceId,
        horizontal: bool,
        vertical: bool,
        high_resolution: bool,
    ) -> bool {
        use aurea_desktop_api::input::StandardInputCapability as Capability;
        let mut observed = Vec::with_capacity(3);
        if horizontal {
            observed.push(Capability::HorizontalScroll);
        }
        if vertical {
            observed.push(Capability::VerticalScroll);
        }
        if high_resolution {
            observed.push(Capability::HighResolutionScroll);
        }
        self.devices.add_observed_capabilities(device, observed)
    }

    /// Returns the stored per-device preference collection.
    pub fn settings(&self) -> &PointingDeviceSettings {
        &self.settings
    }

    /// Returns mutable access to per-device preferences.
    pub fn settings_mut(&mut self) -> &mut PointingDeviceSettings {
        &mut self.settings
    }

    /// Returns the effective pointer preferences for one device.
    pub fn pointer_settings(
        &self,
        device: InputDeviceId,
        fallback: PointerSettings,
    ) -> PointerSettings {
        self.settings.pointer(device, fallback)
    }

    /// Sets a pointer profile only when the device is a registered mouse.
    pub fn set_pointer_settings(
        &mut self,
        device: InputDeviceId,
        settings: PointerSettings,
    ) -> bool {
        let Some(descriptor) = self.devices.device(device) else {
            return false;
        };
        if descriptor.kind != aurea_desktop_api::input::InputDeviceKind::Mouse {
            return false;
        }

        // Persist first: a failed write must not leave a runtime-only profile
        // that the caller mistakes for a durable preference.
        if let Some(identity) = descriptor.persistent_id
            && let Err(error) = self.persistent_pointers.set(identity, settings)
        {
            tracing::warn!(device_id = device.0, %error, "Could not persist pointer preferences; keeping previous settings");
            return false;
        }
        self.settings.set_pointer(&self.devices, device, settings)
    }

    /// Returns touchpad preferences, falling back to the shared defaults.
    pub fn touchpad_settings(&self, device: InputDeviceId) -> TouchpadSettings {
        self.settings.touchpad(device)
    }

    /// Sets touchpad preferences only for a registered touchpad.
    pub fn set_touchpad_settings(
        &mut self,
        device: InputDeviceId,
        settings: TouchpadSettings,
    ) -> bool {
        let Some(descriptor) = self.devices.device(device) else {
            return false;
        };
        if descriptor.kind != aurea_desktop_api::input::InputDeviceKind::Touchpad {
            return false;
        }

        // Persist first so disk errors cannot silently create a temporary-only
        // profile while reporting the request as accepted.
        if let Some(identity) = descriptor.persistent_id
            && let Err(error) = self.persistent_touchpads.set(identity, settings)
        {
            tracing::warn!(device_id = device.0, %error, "Could not persist touchpad preferences; keeping previous settings");
            return false;
        }
        self.settings.set_touchpad(&self.devices, device, settings)
    }

    /// Returns pen preferences for a registered tablet.
    ///
    /// A stable physical identity restores the durable profile. Devices
    /// without one receive a session-only profile and never persist against a
    /// runtime event-node name.
    pub fn pen_settings(&self, device: InputDeviceId) -> Option<PenSettings> {
        let descriptor = self.devices.device(device)?;
        if descriptor.kind != aurea_desktop_api::input::InputDeviceKind::Tablet {
            return None;
        }
        self.session_pens
            .get(&device)
            .copied()
            .or_else(|| {
                descriptor
                    .persistent_id
                    .as_deref()
                    .and_then(|identity| self.persistent_pens.get(identity))
            })
            .or(Some(PenSettings::default()))
    }

    /// Sets pen preferences only for a registered pen tablet.
    ///
    /// Persistence is completed before the session profile is updated. If a
    /// durable write fails, the previously active preference remains intact.
    pub fn set_pen_settings(&mut self, device: InputDeviceId, settings: PenSettings) -> bool {
        let Some(descriptor) = self.devices.device(device) else {
            return false;
        };
        if descriptor.kind != aurea_desktop_api::input::InputDeviceKind::Tablet {
            return false;
        }
        if let Some(identity) = descriptor.persistent_id
            && let Err(error) = self.persistent_pens.set(identity, settings)
        {
            tracing::warn!(device_id = device.0, %error,
                "Could not persist pen preferences; keeping previous settings");
            return false;
        }
        self.session_pens.insert(device, settings);
        true
    }

    /// Returns the effective gesture profile for one registered touchpad.
    pub fn touchpad_gesture_profile(&self, device: InputDeviceId) -> Option<GestureProfile> {
        let descriptor = self.devices.device(device)?;
        if descriptor.kind != aurea_desktop_api::input::InputDeviceKind::Touchpad {
            return None;
        }
        Some(
            self.session_gestures
                .get(&device)
                .cloned()
                .or_else(|| {
                    descriptor
                        .persistent_id
                        .as_deref()
                        .and_then(|identity| self.persistent_gestures.get(identity))
                })
                .unwrap_or_default(),
        )
    }

    /// Persists a validated gesture profile for one touchpad.
    ///
    /// Devices without a stable physical identity keep the setting for this
    /// session only; runtime event-node IDs are never written to disk.
    pub fn set_touchpad_gesture_profile(
        &mut self,
        device: InputDeviceId,
        profile: GestureProfile,
    ) -> bool {
        if profile.validate().is_err() {
            return false;
        }
        let Some(descriptor) = self.devices.device(device) else {
            return false;
        };
        if descriptor.kind != aurea_desktop_api::input::InputDeviceKind::Touchpad {
            return false;
        }
        if let Some(identity) = descriptor.persistent_id.as_deref()
            && let Err(error) = self
                .persistent_gestures
                .set(identity.to_owned(), profile.clone())
        {
            tracing::warn!(device_id = device.0, %error,
                "Could not persist touchpad gesture preferences; keeping previous settings");
            return false;
        }
        self.session_gestures.insert(device, profile);
        true
    }

    /// Stores the result of applying touchpad settings to hardware.
    pub fn set_touchpad_report(&self, device: InputDeviceId, report: TouchpadApplyReport) -> bool {
        self.devices.set_touchpad_report(device, report)
    }

    /// Returns the latest touchpad hardware-application report.
    pub fn touchpad_report(&self, device: InputDeviceId) -> Option<TouchpadApplyReport> {
        self.devices.touchpad_report(device)
    }

    /// Clears preferences and button state associated with a disconnected device.
    pub fn remove_device_state(&mut self, device: InputDeviceId) {
        self.settings.remove(device);
        self.session_gestures.remove(&device);
        self.session_pens.remove(&device);
        self.pressed_buttons.remove(&device);
        self.physical_pressed_buttons
            .retain(|(owner, _), _| *owner != device);
        self.button_mappings
            .retain(|(owner, _), _| *owner != device);
        self.latched_button_mappings
            .retain(|(owner, _), _| *owner != device);
        self.observed_auxiliary_buttons.remove(&device);
    }
}
