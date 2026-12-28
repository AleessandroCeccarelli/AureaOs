// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Input Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Per-connection event sequence allocation.

use aurea_desktop_api::input::InputEventSequence;

/// Allocates strictly increasing event sequence numbers for one device instance.
///
/// Create a fresh sequencer for every connection generation. Exhaustion is
/// reported instead of wrapping, because reusing a sequence could make stale
/// or duplicated events indistinguishable.
#[derive(Debug, Clone)]
pub struct InputEventSequencer {
    next: Option<u64>,
}

impl Default for InputEventSequencer {
    fn default() -> Self {
        Self { next: Some(0) }
    }
}

impl InputEventSequencer {
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the next sequence number, or None after exhausting u64.
    pub fn next_sequence(&mut self) -> Option<InputEventSequence> {
        let current = self.next?;
        self.next = current.checked_add(1);
        Some(InputEventSequence(current))
    }
}

#[cfg(test)]
#[path = "../tests/unit/event_sequence_tests.rs"]
mod tests;
