// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Input Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Native touchscreen contact lifecycle and gesture qualification.

use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

use aurea_desktop_api::input::{
    InputDeviceId,
    touchscreen::{TouchContactEnd, TouchContactId, TouchContactService, TouchContactUpdate},
};

/// Maximum travel before a contact is no longer eligible to be a tap.
const TAP_SLOP_LOGICAL_PX: f64 = 8.0;
/// Maximum duration accepted as a tap.
const TAP_MAX_DURATION_MS: u32 = 500;

#[derive(Debug, Clone, Copy, PartialEq)]
struct Contact {
    origin: (f64, f64),
    down_time: u32,
    moved: bool,
    long_press_reported: bool,
    long_press_deadline: Instant,
}

/// AureaOS-owned state machine for direct-touch contacts.
///
/// This service knows only physical device identity, contact identity,
/// normalized desktop coordinates and timestamps. It does not depend on a
/// compositor, a protocol seat, a window system or a hardware backend.
#[derive(Debug, Default)]
pub struct TouchContactManager {
    active: HashMap<TouchContactId, Contact>,
}

impl TouchContactManager {
    pub fn new() -> Self {
        Self::default()
    }

    /// Starts one contact. Duplicate IDs and non-finite coordinates are rejected.
    pub fn begin(&mut self, id: TouchContactId, location: (f64, f64), time: u32) -> bool {
        if !location.0.is_finite()
            || !location.1.is_finite()
            || self.active.contains_key(&id)
        {
            return false;
        }

        // A multi-finger gesture on one physical touchscreen cannot later be
        // reinterpreted as a series of independent desktop taps.
        let multi_contact = self.active.keys().any(|active| active.device == id.device);
        if multi_contact {
            for (active_id, contact) in &mut self.active {
                if active_id.device == id.device {
                    contact.moved = true;
                }
            }
        }

        self.active.insert(
            id,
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

    /// Updates a contact and reports movement or a long press at most once.
    pub fn update(
        &mut self,
        id: TouchContactId,
        location: (f64, f64),
        time: u32,
    ) -> Option<TouchContactUpdate> {
        let contact = self.active.get_mut(&id)?;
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

    /// Returns stationary contacts whose monotonic long-press deadline elapsed.
    pub fn poll_long_presses(&mut self, now: Instant) -> Vec<TouchContactId> {
        self.active
            .iter_mut()
            .filter_map(|(id, contact)| {
                if !contact.moved
                    && !contact.long_press_reported
                    && now >= contact.long_press_deadline
                {
                    contact.long_press_reported = true;
                    Some(*id)
                } else {
                    None
                }
            })
            .collect()
    }

    pub fn origin(&self, id: TouchContactId) -> Option<(f64, f64)> {
        self.active.get(&id).map(|contact| contact.origin)
    }

    /// Ends a contact; wrapping subtraction handles the 32-bit event clock.
    pub fn finish(&mut self, id: TouchContactId, time: u32) -> Option<TouchContactEnd> {
        let contact = self.active.remove(&id)?;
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
        self.active.retain(|id, _| id.device != device);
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
#[path = "../tests/unit/touchscreen_contacts_tests.rs"]
mod tests;

impl TouchContactService for TouchContactManager {
    fn begin(&mut self, id: TouchContactId, location: (f64, f64), time: u32) -> bool {
        TouchContactManager::begin(self, id, location, time)
    }

    fn update(
        &mut self,
        id: TouchContactId,
        location: (f64, f64),
        time: u32,
    ) -> Option<TouchContactUpdate> {
        TouchContactManager::update(self, id, location, time)
    }

    fn poll_long_presses(&mut self, now: Instant) -> Vec<TouchContactId> {
        TouchContactManager::poll_long_presses(self, now)
    }

    fn origin(&self, id: TouchContactId) -> Option<(f64, f64)> {
        TouchContactManager::origin(self, id)
    }

    fn finish(&mut self, id: TouchContactId, time: u32) -> Option<TouchContactEnd> {
        TouchContactManager::finish(self, id, time)
    }

    fn cancel_device(&mut self, device: InputDeviceId) -> usize {
        TouchContactManager::cancel_device(self, device)
    }

    fn cancel_all(&mut self) -> usize {
        TouchContactManager::cancel_all(self)
    }

    fn active_count(&self) -> usize {
        TouchContactManager::active_count(self)
    }
}
