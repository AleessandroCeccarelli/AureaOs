// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bounded, immutable favorite identities shared by the Shell and compositor.

use std::sync::{Arc, RwLock};

/// The Dock favorite well has exactly five stable positions.
pub const DOCK_FAVORITE_SLOT_COUNT: usize = 5;

/// Immutable favorite identities captured for one render frame.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DockFavoritesSnapshot {
    pub entries: [Option<String>; DOCK_FAVORITE_SLOT_COUNT],
}

impl DockFavoritesSnapshot {
    /// Returns the number of populated favorite slots.
    pub fn len(&self) -> usize {
        self.entries.iter().filter(|entry| entry.is_some()).count()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.iter().all(Option::is_none)
    }
}

#[derive(Clone, Debug, Default)]
pub struct DockFavoritesController {
    state: Arc<RwLock<(u64, DockFavoritesSnapshot)>>,
}

impl DockFavoritesController {
    pub fn new() -> Self {
        Self::default()
    }

    /// Publishes at most five valid, unique desktop-entry IDs in slot order.
    /// Invalid entries are ignored; unused positions remain empty.
    pub fn publish(&self, desktop_entry_ids: impl IntoIterator<Item = String>) -> bool {
        let mut entries: [Option<String>; DOCK_FAVORITE_SLOT_COUNT] =
            std::array::from_fn(|_| None);
        let mut next = 0;
        for id in desktop_entry_ids {
            if next == DOCK_FAVORITE_SLOT_COUNT {
                break;
            }
            if !Self::valid_desktop_entry_id(&id)
                || entries.iter().flatten().any(|existing| existing == &id)
            {
                continue;
            }
            entries[next] = Some(id);
            next += 1;
        }
        let snapshot = DockFavoritesSnapshot { entries };
        let mut state = self.state.write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if state.1 == snapshot {
            return false;
        }
        state.0 = state.0.wrapping_add(1);
        state.1 = snapshot;
        true
    }

    /// Returns the latest immutable favorite snapshot and its revision.
    pub fn snapshot(&self) -> (u64, DockFavoritesSnapshot) {
        let state = self.state.read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        (state.0, state.1.clone())
    }

    fn valid_desktop_entry_id(id: &str) -> bool {
        !id.is_empty()
            && id.len() <= 255
            && id.ends_with(".desktop")
            && id.bytes().all(|byte| {
                byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_')
            })
    }
}

/// Pointer-owned state for one application-to-favorite drag operation.
///
/// The controller deliberately contains no Shell or Wayland handles. It
/// records only a validated desktop-entry identity and the current Dock slot,
/// allowing the compositor to sample animation geometry without mutating
/// persisted favorites before release.
#[derive(Debug, Clone, PartialEq)]
pub struct DockFavoriteDrag {
    desktop_entry_id: String,
    origin: (f64, f64),
    target_slot: Option<usize>,
    target_animation_from: f32,
    target_animation_to: f32,
    target_animation_started: Option<std::time::Instant>,
    started: bool,
}

impl DockFavoriteDrag {
    /// Starts a pending drag from an installed application identity.
    pub fn begin(desktop_entry_id: impl Into<String>, origin: (f64, f64)) -> Option<Self> {
        let desktop_entry_id = desktop_entry_id.into();
        if !DockFavoritesController::valid_desktop_entry_id(&desktop_entry_id)
            || !origin.0.is_finite()
            || !origin.1.is_finite()
        {
            return None;
        }
        Some(Self {
            desktop_entry_id,
            origin,
            target_slot: None,
            target_animation_from: 0.0,
            target_animation_to: 0.0,
            target_animation_started: None,
            started: false,
        })
    }

    /// Updates the drag target after the pointer crosses the platform drag
    /// threshold. A pending press remains an ordinary click below the threshold.
    pub fn update(
        &mut self,
        location: (f64, f64),
        target_slot: Option<usize>,
    ) -> bool {
        if !location.0.is_finite() || !location.1.is_finite() {
            self.set_target(None);
            return false;
        }
        const DRAG_THRESHOLD: f64 = 6.0;
        let dx = location.0 - self.origin.0;
        let dy = location.1 - self.origin.1;
        if dx * dx + dy * dy >= DRAG_THRESHOLD * DRAG_THRESHOLD {
            self.started = true;
        }
        let next_target = if self.started {
            target_slot.filter(|slot| *slot < DOCK_FAVORITE_SLOT_COUNT)
        } else {
            None
        };
        if self.target_slot != next_target {
            self.set_target(next_target);
        }
        self.started
    }

    /// Current favorite slot under the pointer, if a real drag is active.
    pub fn target_slot(&self) -> Option<usize> {
        self.started.then_some(self.target_slot).flatten()
    }

    fn set_target(&mut self, target: Option<usize>) {
        let current = self.target_progress();
        self.target_slot = target;
        self.target_animation_from = current;
        self.target_animation_to = if target.is_some() { 1.0 } else { 0.0 };
        self.target_animation_started = Some(std::time::Instant::now());
    }

    /// Smoothly expands and contracts the target slot for shared Dock geometry.
    ///
    /// Both arrival and departure use a short 150 ms ease-out. Re-targeting
    /// starts from the currently sampled value, avoiding jumps between slots.
    pub fn target_progress(&self) -> f32 {
        const DURATION: f32 = 0.150;
        let Some(started_at) = self.target_animation_started else {
            return self.target_animation_to;
        };
        let linear = (started_at.elapsed().as_secs_f32() / DURATION).clamp(0.0, 1.0);
        let eased = 1.0 - (1.0 - linear) * (1.0 - linear);
        self.target_animation_from
            + (self.target_animation_to - self.target_animation_from) * eased
    }

    /// Returns the application identity only for a valid release over a slot.
    pub fn finish(self) -> Option<(usize, String)> {
        self.target_slot.map(|slot| (slot, self.desktop_entry_id))
    }

    /// Cancels the pending press or active drag without changing favorites.
    pub fn cancel(self) {}
}

#[cfg(test)]
#[path = "../../../tests/unit/desktop/dock_favorites_tests.rs"]
mod tests;
