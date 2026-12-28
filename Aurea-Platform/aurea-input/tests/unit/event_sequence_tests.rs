// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — aurea-input
// Copyright (C) 2026 Alessandro Ceccarelli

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
