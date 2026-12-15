// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pure activation policy for compositor-owned window move gestures.
//!
//! This module deliberately knows nothing about Smithay, Wayland resources,
//! rendering, or window management. The input adapter owns physical button
//! routing; the compositor owns the actual pointer grab and geometry updates.

/// Lifecycle of a primary-button move gesture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MoveGestureState {
    /// A press is being observed, but the pointer has not crossed the drag threshold.
    Pending,
    /// The pointer crossed the threshold and the move may now be applied.
    Active { pointer: (f64, f64) },
    /// The gesture ended without activating or after an active move.
    Finished,
}

/// Tracks only the activation boundary of a move gesture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MoveGesture {
    origin: (f64, f64),
    current: (f64, f64),
    threshold: f64,
    state: MoveGestureState,
}

impl MoveGesture {
    /// Starts a pending gesture at a validated pointer location.
    pub fn begin(pointer: (f64, f64), threshold: f64) -> Option<Self> {
        if !pointer.0.is_finite() || !pointer.1.is_finite() {
            return None;
        }
        Some(Self {
            origin: pointer,
            current: pointer,
            threshold: if threshold.is_finite() {
                threshold.max(0.0)
            } else {
                0.0
            },
            state: MoveGestureState::Pending,
        })
    }

    /// Updates the pointer and reports whether the gesture is active.
    ///
    /// The transition is one-way: once active, small later movements cannot
    /// return the gesture to Pending.
    pub fn update(&mut self, pointer: (f64, f64)) -> bool {
        if !pointer.0.is_finite()
            || !pointer.1.is_finite()
            || self.state == MoveGestureState::Finished
        {
            return false;
        }
        self.current = pointer;
        if self.state == MoveGestureState::Pending {
            let dx = pointer.0 - self.origin.0;
            let dy = pointer.1 - self.origin.1;
            if dx.mul_add(dx, dy * dy) >= self.threshold * self.threshold {
                self.state = MoveGestureState::Active { pointer };
            }
        } else {
            self.state = MoveGestureState::Active { pointer };
        }
        self.is_active()
    }

    /// Ends the gesture and returns whether it had crossed the threshold.
    pub fn finish(&mut self) -> bool {
        let was_active = self.is_active();
        self.state = MoveGestureState::Finished;
        was_active
    }

    pub const fn state(&self) -> MoveGestureState {
        self.state
    }

    pub const fn is_active(&self) -> bool {
        matches!(self.state, MoveGestureState::Active { .. })
    }

    pub const fn current_pointer(&self) -> (f64, f64) {
        self.current
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/tiling/drag/gesture_tests.rs"]
mod tests;
