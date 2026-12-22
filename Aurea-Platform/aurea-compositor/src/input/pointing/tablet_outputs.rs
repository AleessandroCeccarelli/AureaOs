// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Per-device tablet-to-output mapping policies.

use std::collections::{HashMap, HashSet};

use aurea_desktop_api::input::InputDeviceId;

use crate::output::OutputId;

/// Area of the desktop controlled by one tablet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabletOutputTarget {
    /// Map the tablet across the complete enabled desktop.
    All,
    /// Map the tablet to one enabled output.
    Output(OutputId),
}

/// Stores an optional output target for each physical tablet.
#[derive(Debug, Clone, Default)]
pub struct TabletOutputMap {
    assignments: HashMap<InputDeviceId, TabletOutputTarget>,
    unavailable_devices: HashSet<InputDeviceId>,
}

impl TabletOutputMap {
    /// Creates an empty mapping; unassigned tablets use the full desktop.
    pub fn new() -> Self {
        Self::default()
    }

    /// Assigns a tablet to the full desktop or one output.
    pub fn assign(&mut self, device: InputDeviceId, target: TabletOutputTarget) {
        self.unavailable_devices.remove(&device);
        self.assignments.insert(device, target);
    }

    /// Removes an explicit mapping and restores full-desktop behavior.
    pub fn unassign(&mut self, device: InputDeviceId) -> bool {
        self.unavailable_devices.remove(&device);
        self.assignments.remove(&device).is_some()
    }

    /// Marks tablets assigned to a disconnected display as unavailable.
    ///
    /// The stale target is retained so a later single-output configuration
    /// cannot silently capture the tablet. Reassign or unassign the device
    /// explicitly to restore routing.
    pub fn remove_output(&mut self, output: OutputId) {
        for (device, target) in &self.assignments {
            if matches!(target, TabletOutputTarget::Output(assigned) if *assigned == output) {
                self.unavailable_devices.insert(*device);
            }
        }
    }

    /// Removes the mapping belonging to a disconnected tablet.
    pub fn remove_device(&mut self, device: InputDeviceId) {
        self.assignments.remove(&device);
        self.unavailable_devices.remove(&device);
    }

    /// Lists tablets explicitly assigned to one physical output.
    pub fn devices_assigned_to(
        &self,
        output: OutputId,
    ) -> impl Iterator<Item = InputDeviceId> + '_ {
        self.assignments.iter().filter_map(move |(device, target)| {
            matches!(target, TabletOutputTarget::Output(assigned) if *assigned == output)
                .then_some(*device)
        })
    }

    /// Resolves the target against the currently enabled output set.
    ///
    /// A stale explicit assignment is never redirected. The full desktop is
    /// the default only when no unavailable explicit assignment exists.
    pub fn resolve(
        &self,
        device: InputDeviceId,
        enabled_outputs: impl IntoIterator<Item = OutputId>,
    ) -> Option<TabletOutputTarget> {
        let outputs = enabled_outputs.into_iter().collect::<Vec<_>>();
        if outputs.is_empty() || self.unavailable_devices.contains(&device) {
            return None;
        }

        match self.assignments.get(&device).copied() {
            Some(TabletOutputTarget::Output(output)) => outputs
                .contains(&output)
                .then_some(TabletOutputTarget::Output(output)),
            Some(TabletOutputTarget::All) | None => Some(TabletOutputTarget::All),
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/input/pointing/tablet_outputs_tests.rs"]
mod tests;
