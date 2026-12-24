// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Tracks direct touchscreen contact movement and tap qualification.

use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

use aurea_desktop_api::input::InputDeviceId;

use crate::input::coordinator::InteractionKey;

/// Maximum contact travel, in logical pixels, before a tap becomes a drag.
const TAP_SLOP_LOGICAL_PX: f64 = 8.0;
/// Maximum press duration accepted as a tap.
const TAP_MAX_DURATION_MS: u32 = 500;

#[derive(Debug, Clone, Copy, PartialEq)]
struct Contact {
    origin: (f64, f64),
    down_time: u32,
    moved: bool,
    long_press_reported: bool,
    long_press_deadline: Instant,
}

/// Result of ending a touchscreen contact.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchContactEnd {
    Tap,
    Moved,
    Held,
}

/// Update produced while a contact remains down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TouchContactUpdate {
    Moved,
    LongPress,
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
        // A desktop tap is a single-contact gesture. Once contacts overlap,
        // none of the participating fingers may later be reinterpreted as an
        // independent click when another finger is lifted first.
        let multi_contact = self
            .active
            .keys()
            .any(|active_key| active_key.device == key.device);
        if multi_contact {
            for (active_key, contact) in &mut self.active {
                if active_key.device == key.device {
                    contact.moved = true;
                }
            }
        }
        self.active.insert(
            key,
            Contact {
                origin: location,
                down_time: time,
                moved: multi_contact,
                long_press_reported: false,
                long_press_deadline: Instant::now()
                    + Duration::from_millis(u64::from(TAP_MAX_DURATION_MS) + 1),
            },
        );
        true
    }

    /// Updates movement and reports a long press once the hold threshold is
    /// crossed. The compositor must also poll this state while a finger is
    /// stationary; motion samples alone cannot guarantee long-press delivery.
    pub fn update(
        &mut self,
        key: InteractionKey,
        location: (f64, f64),
        time: u32,
    ) -> Option<TouchContactUpdate> {
        let contact = self.active.get_mut(&key)?;
        if !location.0.is_finite() || !location.1.is_finite() {
            return None;
        }
        let dx = location.0 - contact.origin.0;
        let dy = location.1 - contact.origin.1;
        if dx.mul_add(dx, dy * dy) > TAP_SLOP_LOGICAL_PX * TAP_SLOP_LOGICAL_PX {
            contact.moved = true;
        }
        if contact.moved {
            return Some(TouchContactUpdate::Moved);
        }
        if !contact.long_press_reported
            && time.wrapping_sub(contact.down_time) > TAP_MAX_DURATION_MS
        {
            contact.long_press_reported = true;
            return Some(TouchContactUpdate::LongPress);
        }
        None
    }

    /// Returns every stationary contact whose long-press deadline has
    /// elapsed, marking each result as reported exactly once. Call this from
    /// the compositor event loop even when no further touch motion arrives.
    pub fn poll_long_presses(&mut self, now: Instant) -> Vec<InteractionKey> {
        self.active
            .iter_mut()
            .filter_map(|(key, contact)| {
                if !contact.moved
                    && !contact.long_press_reported
                    && now >= contact.long_press_deadline
                {
                    contact.long_press_reported = true;
                    Some(*key)
                } else {
                    None
                }
            })
            .collect()
    }

    /// Returns the original contact position while the sequence is active.
    pub fn origin(&self, key: InteractionKey) -> Option<(f64, f64)> {
        self.active.get(&key).map(|contact| contact.origin)
    }

    /// Ends a contact. Wrapping subtraction handles the 32-bit Wayland clock.
    pub fn finish(&mut self, key: InteractionKey, time: u32) -> Option<TouchContactEnd> {
        let contact = self.active.remove(&key)?;
        let elapsed = time.wrapping_sub(contact.down_time);
        Some(if contact.moved {
            TouchContactEnd::Moved
        } else if elapsed <= TAP_MAX_DURATION_MS {
            TouchContactEnd::Tap
        } else {
            TouchContactEnd::Held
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
