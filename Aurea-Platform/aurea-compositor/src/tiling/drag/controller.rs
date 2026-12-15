// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Composes move-gesture activation with window-drag geometry.
//!
//! This controller is backend-independent. A Smithay pointer-grab adapter can
//! own it, feed logical pointer samples, display its preview, and apply the
//! returned geometry without duplicating threshold or offset policy.

use super::{
    DragSession, SnapPreview, TileRect,
    gesture::{MoveGesture, MoveGestureState},
    preview_at,
};

/// Geometry update produced by one pointer sample.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DragUpdate {
    /// The pointer has not crossed the activation threshold; do not move the window.
    Pending,
    /// The gesture is active and the window may be moved to this rectangle.
    Active {
        window: TileRect,
        snap: Option<SnapPreview>,
    },
}

/// Backend-independent state for one compositor-owned window move.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MoveDragController {
    gesture: MoveGesture,
    session: DragSession,
}

impl MoveDragController {
    /// Begins a move while preserving the pointer's offset from the window origin.
    pub fn begin(pointer: (f64, f64), window: TileRect, threshold: f64) -> Option<Self> {
        Some(Self {
            gesture: MoveGesture::begin(pointer, threshold)?,
            session: DragSession::begin(pointer, window)?,
        })
    }

    /// Feeds a logical pointer sample and returns geometry only after activation.
    ///
    /// Invalid samples leave both the activation policy and drag geometry unchanged.
    pub fn update(
        &mut self,
        pointer: (f64, f64),
        output: Option<TileRect>,
        gap: i32,
    ) -> Option<DragUpdate> {
        if !self.gesture.update(pointer) || !self.session.update(pointer) {
            return match self.gesture.state() {
                MoveGestureState::Pending => Some(DragUpdate::Pending),
                MoveGestureState::Active { .. } => None,
                MoveGestureState::Finished => None,
            };
        }

        let window = self.session.window_rect()?;
        let snap = output.and_then(|bounds| preview_at(pointer, bounds, gap));
        Some(DragUpdate::Active { window, snap })
    }

    /// Ends the gesture and reports whether a real move was activated.
    pub fn finish(&mut self) -> bool {
        self.gesture.finish()
    }

    /// Returns whether the pointer has crossed the move threshold.
    pub const fn is_active(&self) -> bool {
        self.gesture.is_active()
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/tiling/drag/controller_tests.rs"]
mod tests;
