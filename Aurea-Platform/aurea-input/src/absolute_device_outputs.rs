// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Input Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Hardware-neutral assignment of absolute input devices to display identities.

use std::collections::{HashMap, HashSet};
use std::hash::Hash;

use aurea_desktop_api::input::InputDeviceId;

/// Keeps explicit absolute-device targets and prevents unsafe fallback after loss.
#[derive(Debug, Clone)]
pub struct AbsoluteDeviceOutputMap<O> {
    assignments: HashMap<InputDeviceId, O>,
    unavailable_devices: HashSet<InputDeviceId>,
}

impl<O> Default for AbsoluteDeviceOutputMap<O> {
    fn default() -> Self {
        Self {
            assignments: HashMap::new(),
            unavailable_devices: HashSet::new(),
        }
    }
}

impl<O: Copy + Eq + Hash> AbsoluteDeviceOutputMap<O> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn assign(&mut self, device: InputDeviceId, output: O) {
        self.unavailable_devices.remove(&device);
        self.assignments.insert(device, output);
    }

    pub fn unassign(&mut self, device: InputDeviceId) -> bool {
        self.unavailable_devices.remove(&device);
        self.assignments.remove(&device).is_some()
    }

    pub fn assignment_status(&self, device: InputDeviceId) -> (Option<O>, bool) {
        (
            self.assignments.get(&device).copied(),
            self.unavailable_devices.contains(&device),
        )
    }

    pub fn devices_assigned_to(&self, output: O) -> impl Iterator<Item = InputDeviceId> + '_ {
        self.assignments
            .iter()
            .filter_map(move |(device, assigned)| (*assigned == output).then_some(*device))
    }

    pub fn remove_output(&mut self, output: O) {
        for (device, assigned) in &self.assignments {
            if *assigned == output {
                self.unavailable_devices.insert(*device);
            }
        }
    }

    pub fn suspend(&mut self, device: InputDeviceId) {
        self.unavailable_devices.insert(device);
    }

    pub fn remove_device(&mut self, device: InputDeviceId) {
        self.assignments.remove(&device);
        self.unavailable_devices.remove(&device);
    }

    /// Explicit stale targets never redirect; automatic routing requires one output.
    pub fn resolve(
        &self,
        device: InputDeviceId,
        enabled_outputs: impl IntoIterator<Item = O>,
    ) -> Option<O> {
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
