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
mod tests {
    use super::*;

    #[test]
    fn sequence_is_strictly_increasing() {
        let mut sequencer = InputEventSequencer::new();
        assert_eq!(sequencer.next_sequence(), Some(InputEventSequence(0)));
        assert_eq!(sequencer.next_sequence(), Some(InputEventSequence(1)));
        assert_eq!(sequencer.next_sequence(), Some(InputEventSequence(2)));
    }

    #[test]
    fn sequence_exhaustion_never_wraps() {
        let mut sequencer = InputEventSequencer {
            next: Some(u64::MAX),
        };
        assert_eq!(
            sequencer.next_sequence(),
            Some(InputEventSequence(u64::MAX))
        );
        assert_eq!(sequencer.next_sequence(), None);
        assert_eq!(sequencer.next_sequence(), None);
    }

    #[test]
    fn new_connection_sequencer_starts_a_new_sequence() {
        let mut first = InputEventSequencer::new();
        assert_eq!(first.next_sequence(), Some(InputEventSequence(0)));
        assert_eq!(first.next_sequence(), Some(InputEventSequence(1)));

        let mut reconnected = InputEventSequencer::new();
        assert_eq!(reconnected.next_sequence(), Some(InputEventSequence(0)));
    }
}
