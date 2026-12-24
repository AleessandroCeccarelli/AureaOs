// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Track physical touch identities and translate them into reusable Wayland seat slots.

use std::collections::HashMap;

use aurea_desktop_api::input::InputDeviceId;

/// Assigns a unique seat-wide slot to each physical-device touch point.
///
/// libinput slot identifiers are scoped to their originating device. A single
/// Wayland seat therefore needs a translation layer when several touchscreens
/// are active simultaneously. Released seat slots are recycled so a long-lived
/// session cannot exhaust its slot counter through ordinary touch activity.
#[derive(Debug, Default)]
struct ActiveTouchContact {
    wayland_slot: u32,
    sequence: u64,
}

#[derive(Debug, Default)]
pub struct TouchscreenSlotMap {
    active: HashMap<(InputDeviceId, u32), ActiveTouchContact>,
    free_slots: Vec<u32>,
    next_slot: u32,
    next_sequence: u64,
}

impl TouchscreenSlotMap {
    /// Creates an empty slot map.
    pub fn new() -> Self {
        Self::default()
    }

    /// Allocates a seat slot for a new physical contact.
    ///
    /// An already active physical slot is rejected: a second Down must never
    /// reuse the first contact's Wayland slot.
    pub fn acquire(&mut self, device: InputDeviceId, slot: u32) -> Option<u32> {
        if self.active.contains_key(&(device, slot)) {
            return None;
        }

        let sequence = self.next_sequence;
        self.next_sequence = self.next_sequence.checked_add(1)?;
        let wayland_slot = match self.free_slots.pop() {
            Some(id) => id,
            None => {
                let id = self.next_slot;
                self.next_slot = self.next_slot.checked_add(1)?;
                id
            }
        };
        self.active.insert(
            (device, slot),
            ActiveTouchContact {
                wayland_slot,
                sequence,
            },
        );
        Some(wayland_slot)
    }

    /// Returns the seat slot for an already active physical contact.
    pub fn get(&self, device: InputDeviceId, slot: u32) -> Option<u32> {
        self.active
            .get(&(device, slot))
            .map(|contact| contact.wayland_slot)
    }

    /// Returns the stable numeric identity assigned to an active contact.
    ///
    /// The identity is allocated independently of the reusable Wayland slot
    /// and remains stable until that contact is released. It can therefore be
    /// used as the sequence component of the interaction coordinator key.
    pub fn sequence(&self, device: InputDeviceId, slot: u32) -> Option<u64> {
        self.active.get(&(device, slot)).map(|contact| contact.sequence)
    }

    /// Releases one touch point after its up event.
    pub fn release(&mut self, device: InputDeviceId, slot: u32) -> Option<u32> {
        let contact = self.active.remove(&(device, slot))?;
        self.free_slots.push(contact.wayland_slot);
        Some(contact.wayland_slot)
    }

    /// Releases all active touch points belonging to a disconnected device.
    pub fn remove_device(&mut self, device: InputDeviceId) -> Vec<u32> {
        let keys = self
            .active
            .keys()
            .filter(|(active_device, _)| *active_device == device)
            .copied()
            .collect::<Vec<_>>();

        let released = keys
            .into_iter()
            .filter_map(|key| self.active.remove(&key).map(|contact| contact.wayland_slot))
            .collect::<Vec<_>>();
        self.free_slots.extend(released.iter().copied());
        released.into_iter().collect()
    }

    /// Clears every active contact after a true seat-wide Wayland cancellation.
    /// Device-specific cancellation should use `remove_device` and release only
    /// the returned seat slots, preserving contacts owned by other devices.
    pub fn clear_all(&mut self) -> usize {
        let released = self
            .active
            .drain()
            .map(|(_, contact)| contact.wayland_slot)
            .collect::<Vec<_>>();
        let cleared = released.len();
        self.free_slots.extend(released);
        cleared
    }

    /// Returns the number of currently active physical touch points.
    pub fn active_count(&self) -> usize {
        self.active.len()
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/input/pointing/touchscreen_slots_tests.rs"]
mod tests;
