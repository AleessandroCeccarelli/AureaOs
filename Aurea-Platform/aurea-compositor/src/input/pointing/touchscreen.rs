// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Direct-touch display device detection and monitor assignment.

use std::collections::{HashMap, HashSet};

use aurea_desktop_api::input::InputDeviceId;
#[cfg(feature = "drm")]
use smithay::reexports::input::{Device, DeviceCapability};

use crate::output::OutputId;

/// Resolves each touchscreen to the display it physically controls.
///
/// A single active output is a safe automatic default. With multiple outputs,
/// an explicit device-to-output assignment is required to avoid sending touch
/// coordinates to the wrong monitor.
#[derive(Debug, Clone, Default)]
pub struct TouchscreenOutputMap {
    assignments: HashMap<InputDeviceId, OutputId>,
    unavailable_devices: HashSet<InputDeviceId>,
}

impl TouchscreenOutputMap {
    /// Creates an empty touchscreen assignment map.
    pub fn new() -> Self {
        Self::default()
    }

    /// Assigns a touchscreen to a specific output.
    pub fn assign(&mut self, device: InputDeviceId, output: OutputId) {
        self.unavailable_devices.remove(&device);
        self.assignments.insert(device, output);
    }

    /// Removes an explicit assignment for a touchscreen.
    pub fn unassign(&mut self, device: InputDeviceId) -> bool {
        self.unavailable_devices.remove(&device);
        self.assignments.remove(&device).is_some()
    }

    /// Returns the stored explicit target and whether routing is suspended.
    ///
    /// The target is retained when a display disappears so Settings can
    /// distinguish an unavailable assignment from a device with no assignment.
    pub fn assignment_status(
        &self,
        device: InputDeviceId,
    ) -> (Option<OutputId>, bool) {
        (
            self.assignments.get(&device).copied(),
            self.unavailable_devices.contains(&device),
        )
    }

    /// Returns devices explicitly assigned to an output.
    ///
    /// The snapshot lets the compositor cancel output-bound interactions
    /// before the assignment is marked unavailable.
    pub fn devices_assigned_to(
        &self,
        output: OutputId,
    ) -> impl Iterator<Item = InputDeviceId> + '_ {
        self.assignments.iter().filter_map(move |(device, assigned)| {
            (*assigned == output).then_some(*device)
        })
    }

    /// Marks devices assigned to a disconnected display as unavailable.
    ///
    /// The stale target is retained so a later single-output configuration
    /// cannot silently capture the touchscreen. Reassign or unassign the
    /// device explicitly to restore routing.
    pub fn remove_output(&mut self, output: OutputId) {
        for (device, assigned) in &self.assignments {
            if *assigned == output {
                self.unavailable_devices.insert(*device);
            }
        }
    }

    /// Suspends routing while preserving the explicit assignment.
    ///
    /// This prevents a remembered touchscreen from falling back to another
    /// monitor when its intended display is absent or identity-ambiguous.
    pub fn suspend(&mut self, device: InputDeviceId) {
        self.unavailable_devices.insert(device);
    }

    /// Removes every assignment belonging to a disconnected device.
    pub fn remove_device(&mut self, device: InputDeviceId) {
        self.assignments.remove(&device);
        self.unavailable_devices.remove(&device);
    }

    /// Resolves an assignment against the currently enabled outputs.
    ///
    /// A stale explicit assignment is never silently redirected. If no
    /// assignment exists, automatic routing is allowed only for one output.
    pub fn resolve(
        &self,
        device: InputDeviceId,
        enabled_outputs: impl IntoIterator<Item = OutputId>,
    ) -> Option<OutputId> {
        let outputs = enabled_outputs.into_iter().collect::<Vec<_>>();
        if self.unavailable_devices.contains(&device) {
            return None;
        }
        if let Some(assigned) = self.assignments.get(&device) {
            return outputs.contains(assigned).then_some(*assigned);
        }

        (outputs.len() == 1).then(|| outputs[0])
    }
}

/// Returns whether a libinput device exposes direct-touch input.
#[cfg(feature = "drm")]
pub(super) fn supports(device: &Device) -> bool {
    device.has_capability(DeviceCapability::Touch)
        && !device.has_capability(DeviceCapability::TabletTool)
        && !device.has_capability(DeviceCapability::TabletPad)
}

#[cfg(test)]
#[path = "../../../tests/unit/input/pointing/touchscreen_tests.rs"]
mod tests;
