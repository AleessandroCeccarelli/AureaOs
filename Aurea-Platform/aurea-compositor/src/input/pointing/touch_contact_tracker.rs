// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Tracks direct touchscreen contact movement and tap qualification.

use std::collections::HashMap;

use aurea_desktop_api::input::InputDeviceId;

use super::coordinator::InteractionKey;

/// Maximum contact travel, in logical pixels, before a tap becomes a drag.
const TAP_SLOP_LOGICAL_PX: f64 = 8.0;
/// Maximum press duration accepted as a tap.
const TAP_MAX_DURATION_MS: u32 = 500;

#[derive(Debug, Clone, Copy, PartialEq)]
struct Contact {
    origin: (f64, f64),
    latest: (f64, f64),
    down_time: u32,
    moved: bool,
}

/// Result of ending a touchscreen contact.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchContactEnd {
    Tap,
    Drag,
    Cancelled,
}

/// Per-contact movement and duration recognition. This deliberately does not
/// synthesize pointer events or decide which desktop action a tap invokes.
#[derive(Debug, Default)]
pub struct TouchContactTracker {
    active: HashMap<InteractionKey, Contact>,
}

impl TouchContactTracker {
    pub fn new() -> Self {
        Self::default()
    }

    /// Starts tracking one physical contact.
    pub fn begin(&mut self, key: InteractionKey, location: (f64, f64), time: u32) -> bool {
        if !location.0.is_finite() || !location.1.is_finite() || self.active.contains_key(&key) {
            return false;
        }
        self.active.insert(
            key,
            Contact {
                origin: location,
                latest: location,
                down_time: time,
                moved: false,
            },
        );
        true
    }

    /// Updates the contact and permanently marks it as a drag after tap slop.
    pub fn update(&mut self, key: InteractionKey, location: (f64, f64)) -> bool {
        let Some(contact) = self.active.get_mut(&key) else {
            return false;
        };
        if !location.0.is_finite() || !location.1.is_finite() {
            return false;
        }
        contact.latest = location;
        let dx = location.0 - contact.origin.0;
        let dy = location.1 - contact.origin.1;
        if dx.mul_add(dx, dy * dy) > TAP_SLOP_LOGICAL_PX * TAP_SLOP_LOGICAL_PX {
            contact.moved = true;
        }
        true
    }

    /// Ends a contact. Wrapping subtraction handles the 32-bit Wayland clock.
    pub fn finish(&mut self, key: InteractionKey, time: u32) -> Option<TouchContactEnd> {
        let contact = self.active.remove(&key)?;
        let elapsed = time.wrapping_sub(contact.down_time);
        Some(if !contact.moved && elapsed <= TAP_MAX_DURATION_MS {
            TouchContactEnd::Tap
        } else {
            TouchContactEnd::Drag
        })
    }

    pub fn cancel_device(&mut self, device: InputDeviceId) -> usize {
        let before = self.active.len();
        self.active.retain(|key, _| key.device != device);
        before - self.active.len()
    }

    pub fn cancel_all(&mut self) -> usize {
        let count = self.active.len();
        self.active.clear();
        count
    }

    pub fn active_count(&self) -> usize {
        self.active.len()
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/input/pointing/touch_contact_tracker_tests.rs"]
mod tests;
