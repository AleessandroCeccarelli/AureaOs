// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Deadline bookkeeping for visible animated emoji.
//!
//! This module deliberately owns no timer, thread, event loop or output.
//! It exposes the earliest deadline to the compositor, which remains
//! responsible for waiting and requesting a frame on the affected output.

use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

/// Bounded, per-key frame deadlines for compositor-owned animated artwork.
/// The limit matches `EmojiAnimationCache::MAX_ENTRIES`.
#[derive(Debug, Default)]
pub(super) struct AnimationRedrawSchedule {
    deadlines: BTreeMap<String, Instant>,
}

impl AnimationRedrawSchedule {
    const MAX_ENTRIES: usize = 16;
}


impl AnimationRedrawSchedule {
    /// Stores the next frame boundary for one animation.
    ///
    /// Replacing a key's deadline coalesces repeated draw requests and avoids
    /// accumulating stale wakeups while an animation remains visible.
    pub(super) fn schedule(&mut self, key: &str, delay: Duration, now: Instant) {
        if !self.deadlines.contains_key(key) && self.deadlines.len() >= Self::MAX_ENTRIES {
            return;
        }
        if let Some(deadline) = now.checked_add(delay) {
            self.deadlines.insert(key.to_owned(), deadline);
        } else {
            // An unrepresentable deadline must never panic the compositor.
            self.deadlines.remove(key);
        }
    }

    /// Returns the earliest pending frame boundary.
    pub(super) fn next_deadline(&self) -> Option<Instant> {
        self.deadlines.values().copied().min()
    }

    /// Removes every deadline that is due at the supplied monotonic instant.
    pub(super) fn take_due(&mut self, now: Instant) -> Vec<String> {
        let due = self
            .deadlines
            .iter()
            .filter_map(|(key, deadline)| (*deadline <= now).then_some(key.clone()))
            .collect::<Vec<_>>();
        for key in &due {
            self.deadlines.remove(key);
        }
        due
    }

    /// Cancels scheduling when an animation is hidden, removed or completed.
    pub(super) fn cancel(&mut self, key: &str) -> bool {
        self.deadlines.remove(key).is_some()
    }
}
