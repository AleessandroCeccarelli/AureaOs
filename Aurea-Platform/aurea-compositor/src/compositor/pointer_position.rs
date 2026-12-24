// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! AureaOS-owned global logical pointer position.

/// Authoritative compositor pointer coordinates, independent of Wayland types.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct PointerPosition {
    x: f64,
    y: f64,
}

impl PointerPosition {
    pub(super) fn new(x: f64, y: f64) -> Option<Self> {
        (x.is_finite() && y.is_finite()).then_some(Self { x, y })
    }

    pub(super) fn coordinates(self) -> (f64, f64) {
        (self.x, self.y)
    }
}

/// Owns pointer position after the initial Wayland-seat bootstrap.
#[derive(Debug, Default)]
pub(super) struct PointerPositionState {
    position: Option<PointerPosition>,
}

impl PointerPositionState {
    pub(super) fn current(&self) -> Option<PointerPosition> {
        self.position
    }

    pub(super) fn clear(&mut self) {
        self.position = None;
    }

    pub(super) fn set(&mut self, x: f64, y: f64) -> bool {
        let Some(position) = PointerPosition::new(x, y) else {
            return false;
        };
        self.position = Some(position);
        true
    }
}

#[cfg(test)]
#[path = "../../tests/unit/compositor/pointer_position_tests.rs"]
mod tests;
