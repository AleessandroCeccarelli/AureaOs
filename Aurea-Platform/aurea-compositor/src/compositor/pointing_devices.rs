// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! pointing devices operations for AureaCompositor.

use super::*;

impl AureaCompositor {
    pub fn pointing_devices(&self) -> &PointingDeviceService {
        self.pointer_manager.devices()
    }

    /// Resolves physical mouse buttons while preserving their mapping through release.
    pub(crate) fn resolve_pointer_button_event(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
        physical: u32,
        pressed: bool,
    ) -> Option<u32> {
        self.pointer_manager
            .resolve_button_event(device, physical, pressed)
    }

    /// Returns auxiliary button codes actually observed from this mouse.
    pub fn observed_pointer_auxiliary_buttons(
        &self,
        device: aurea_desktop_api::input::InputDeviceId,
    ) -> Vec<u32> {
        self.pointer_manager.observed_auxiliary_buttons(device)
    }

    /// Records a physical auxiliary mouse button after a real libinput event.
    pub(crate) fn record_observed_pointer_auxiliary_button(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
        physical: u32,
    ) -> bool {
        self.pointer_manager
            .record_observed_auxiliary_button(device, physical)
    }

    /// Returns the effective action assigned to an auxiliary mouse button.
    pub fn pointer_button_mapping_action(
        &self,
        device: aurea_desktop_api::input::InputDeviceId,
        physical: u32,
    ) -> aurea_desktop_api::input::PointerButtonAction {
        self.pointer_manager.button_mapping_action(device, physical)
    }

    /// Configures one auxiliary button on a connected mouse.
    pub fn set_pointer_button_mapping(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
        mapping: aurea_desktop_api::input::PointerButtonMapping,
    ) -> bool {
        self.pointer_manager.set_button_mapping(device, mapping)
    }

    /// Publishes scroll features confirmed by real input events.
    pub fn record_observed_scroll_capabilities(
        &self,
        device: aurea_desktop_api::input::InputDeviceId,
        horizontal: bool,
        vertical: bool,
        high_resolution: bool,
    ) -> bool {
        self.pointer_manager.record_observed_scroll_capabilities(
            device,
            horizontal,
            vertical,
            high_resolution,
        )
    }

    /// Registers a discovered pointing device and reconciles its per-device preferences.
    pub(crate) fn register_pointing_device(
        &mut self,
        descriptor: aurea_desktop_api::input::InputDeviceDescriptor,
    ) -> bool {
        let device_id = descriptor.id;
        let is_tablet = descriptor.kind == aurea_desktop_api::input::InputDeviceKind::Tablet;
        let is_touchpad = descriptor.kind == aurea_desktop_api::input::InputDeviceKind::Touchpad;
        let is_touchscreen =
            descriptor.kind == aurea_desktop_api::input::InputDeviceKind::Touchscreen;
        let persistent_id = descriptor.persistent_id.clone();

        // libinput can re-announce a sysname after capability changes or
        // physical replacement. A changed class or a conflicting stable
        // hardware identity is a lifecycle boundary: release held state and
        // discard the old device-scoped runtime preferences before reconnect.
        let identity_changed = self
            .pointer_manager
            .devices()
            .device(device_id)
            .is_some_and(|current| {
                current.kind != descriptor.kind
                    // A transition between a stable identity and no stable
                    // identity is also a lifecycle boundary. Keeping runtime
                    // calibration or output routing in that case could apply
                    // a previous device's profile to an unverified device.
                    || current.persistent_id != descriptor.persistent_id
                    || matches!(
                        (current.vendor_id, descriptor.vendor_id),
                        (Some(previous), Some(next)) if previous != next
                    )
                    || matches!(
                        (current.product_id, descriptor.product_id),
                        (Some(previous), Some(next)) if previous != next
                    )
            });
        if identity_changed {
            tracing::info!(
                device_id = device_id.0,
                new_kind = ?descriptor.kind,
                "Pointing device identity or classification changed; resetting its runtime state"
            );
            self.disconnect_pointing_device(device_id);
        }

        if !self.pointer_manager.connect(descriptor) {
            return false;
        }
        if is_tablet
            && let Some(identity) = persistent_id
            && let Some(profile) = self.tablet_profiles.get(&identity)
        {
            self.tablet_calibrations.set(device_id, profile);
        }
        if is_touchscreen
            && let Some(identity) = self
                .pointer_manager
                .devices()
                .device(device_id)
                .and_then(|descriptor| descriptor.persistent_id.clone())
        {
            if let Some(profile) = self.touchscreen_calibration_store.get(&identity) {
                self.touchscreen_calibrations.set(device_id, profile);
            }
            if let Some(monitor_key) = self.touchscreen_output_store.get(&identity) {
                if let Some(output) = self
                    .display_unit_keys
                    .iter()
                    .find_map(|(output, key)| (key == monitor_key).then_some(*output))
                    && self
                        .output_manager
                        .registry()
                        .get(output)
                        .is_some_and(|display| display.is_enabled())
                {
                    self.touchscreen_outputs.assign(device_id, output);
                } else {
                    // A saved target that is missing or ambiguous must never
                    // degrade to the single-monitor fallback.
                    self.touchscreen_outputs.suspend(device_id);
                }
            }
        }
        if is_touchpad
            && let Some(profile) = self.pointer_manager.touchpad_gesture_profile(device_id)
        {
            // A malformed persisted profile is rejected by the store loader;
            // this setter remains fallible so invalid runtime input is safe too.
            let _ = self
                .interaction_engine
                .set_device_profile(device_id, profile);
        }
        true
    }

    /// Clears protocol state and unregisters a disconnected pointing device.
    pub(crate) fn disconnect_pointing_device(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
    ) -> bool {
        // A physical unplug can happen while a mouse button or touchpad
        // click is held. Deliver the seat-level release before the manager
        // drops the device's pressed-button bookkeeping.
        let time = smithay::utils::Clock::<smithay::utils::Monotonic>::new()
            .now()
            .as_millis();
        self.release_pointer_buttons_for_device(device, time);
        // Retire every provider-owned sequence before the physical device
        // disappears, including contacts that never emitted TouchCancel.
        self.interaction_coordinator.cancel_device(device);
        self.interaction_engine.remove_device(device);
        self.touch_contact_tracker.cancel_device(device);
        #[cfg(feature = "drm")]
        self.clear_pointing_device_state(device, time);
        #[cfg(not(feature = "drm"))]
        self.remove_pointing_device_state(device);
        self.pointer_manager.disconnect(device)
    }

    /// Assigns an absolute pointer-capable device to one enabled display.
    pub fn assign_absolute_pointer_output(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
        output: OutputId,
    ) -> bool {
        use aurea_desktop_api::input::{InputDeviceProvider, StandardInputCapability};
        if !self
            .pointer_manager
            .devices()
            .device(device)
            .is_some_and(|descriptor| {
                descriptor
                    .capabilities
                    .supports(StandardInputCapability::PointerMotion)
            })
            || !self
                .output_manager
                .registry()
                .get(output)
                .is_some_and(|display| display.is_enabled())
        {
            return false;
        }
        self.absolute_pointer_outputs.assign(device, output);
        true
    }

    /// Removes an explicit absolute-pointer mapping; single-output fallback applies.
    pub fn unassign_absolute_pointer_output(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
    ) -> bool {
        self.absolute_pointer_outputs.unassign(device)
    }

    /// Resolves the output without guessing on multi-monitor desktops.
    pub fn absolute_pointer_output(
        &self,
        device: aurea_desktop_api::input::InputDeviceId,
    ) -> Option<OutputId> {
        let enabled = self
            .output_manager
            .registry()
            .iter()
            .filter(|output| output.is_enabled())
            .map(|output| output.id());
        self.absolute_pointer_outputs.resolve(device, enabled)
    }

    /// Routes a normalized physical tablet-pad sample through AureaOS state.
    pub(crate) fn apply_tablet_pad_event(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
        event: aurea_desktop_api::input::InputTabletPadEvent,
    ) -> aurea_input::TabletPadTransition {
        self.pointer_manager.apply_tablet_pad_event(device, event)
    }

    /// Retires AureaOS tablet-pad state on physical disconnection.
    pub(crate) fn remove_tablet_pad_state(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
    ) -> bool {
        self.pointer_manager.remove_tablet_pad(device)
    }

    /// Claims the active physical source for a native pen.
    pub(crate) fn claim_native_tablet_source(
        &mut self,
        id: aurea_input::TabletToolId,
    ) -> Option<aurea_input::TabletToolId> {
        self.pointer_manager.claim_native_tablet_source(id)
    }

    /// Releases the active physical source for a native pen.
    pub(crate) fn release_native_tablet_source(
        &mut self,
        id: aurea_input::TabletToolId,
    ) -> bool {
        self.pointer_manager.release_native_tablet_source(id)
    }

    /// Checks ownership of the active native pen source.
    pub(crate) fn owns_native_tablet_source(
        &self,
        id: aurea_input::TabletToolId,
    ) -> bool {
        self.pointer_manager.owns_native_tablet_source(id)
    }

    /// Registers physical tablet tool identity and hardware capabilities.
    pub(crate) fn register_native_tablet_tool(
        &mut self,
        id: aurea_input::TabletToolId,
        metadata: aurea_input::TabletToolMetadata,
    ) -> bool {
        self.pointer_manager.register_native_tablet_tool(id, metadata)
    }

    /// Returns native tablet metadata for a registered physical tool.
    pub(crate) fn native_tablet_tool_metadata(
        &self,
        id: aurea_input::TabletToolId,
    ) -> Option<aurea_input::TabletToolMetadata> {
        self.pointer_manager.native_tablet_tool_metadata(id)
    }

    /// Stores validated native pen samples in the active AureaOS tool state.
    pub(crate) fn apply_native_tablet_sample(
        &mut self,
        id: aurea_input::TabletToolId,
        sample: aurea_input::TabletToolSample,
    ) -> Option<aurea_input::TabletToolUpdate> {
        self.pointer_manager.apply_native_tablet_sample(id, sample)
    }

    /// Applies a normalized tablet-tool transition through AureaOS policy.
    pub(crate) fn apply_tablet_tool_transition(
        &mut self,
        id: aurea_input::TabletToolId,
        kind: aurea_desktop_api::input::InputTabletEventKind,
        button: Option<(u32, aurea_desktop_api::input::InputButtonState)>,
    ) -> aurea_input::TabletToolTransition {
        self.pointer_manager.apply_tablet_tool_transition(id, kind, button)
    }

    /// Clears AureaOS tablet-tool lifecycle state on physical disconnection.
    pub(crate) fn remove_tablet_tool_state(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
    ) -> usize {
        self.pointer_manager.remove_tablet_tools(device)
    }

    /// Validates normalized tablet coordinates and axes with AureaOS policy.
    pub(crate) fn normalize_tablet_tool_sample(
        &self,
        device: aurea_desktop_api::input::InputDeviceId,
        sample: aurea_input::TabletToolSample,
    ) -> aurea_input::TabletToolUpdate {
        self.pointer_manager.normalize_tablet_tool_sample(device, sample)
    }
}
