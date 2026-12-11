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
mod tests {
    use super::*;

    fn window() -> TileRect {
        TileRect::new(200, 150, 800, 600).unwrap()
    }

    fn output() -> TileRect {
        TileRect::new(0, 0, 1920, 1080).unwrap()
    }

    #[test]
    fn controller_does_not_move_before_threshold() {
        let mut drag = MoveDragController::begin((240.0, 175.0), window(), 6.0).unwrap();
        assert_eq!(
            drag.update((243.0, 177.0), Some(output()), 8),
            Some(DragUpdate::Pending)
        );
        assert!(!drag.is_active());
    }

    #[test]
    fn controller_preserves_grab_offset_after_activation() {
        let mut drag = MoveDragController::begin((240.0, 175.0), window(), 6.0).unwrap();
        assert_eq!(
            drag.update((340.0, 275.0), Some(output()), 8),
            Some(DragUpdate::Active {
                window: TileRect::new(300, 250, 800, 600).unwrap(),
                snap: None,
            })
        );
    }

    #[test]
    fn controller_returns_edge_preview_only_after_activation() {
        let mut drag = MoveDragController::begin((240.0, 175.0), window(), 6.0).unwrap();
        assert_eq!(
            drag.update((3.0, 500.0), Some(output()), 8),
            Some(DragUpdate::Active {
                window: TileRect::new(-37, 475, 800, 600).unwrap(),
                snap: preview_at((3.0, 500.0), output(), 8),
            })
        );
    }

    #[test]
    fn controller_finish_reports_activation_once() {
        let mut pending = MoveDragController::begin((0.0, 0.0), window(), 5.0).unwrap();
        assert!(!pending.finish());
        assert!(!pending.finish());

        let mut active = MoveDragController::begin((0.0, 0.0), window(), 5.0).unwrap();
        assert!(active.update((5.0, 0.0), None, 0).is_some());
        assert!(active.finish());
        assert!(!active.finish());
    }

    #[test]
    fn controller_rejects_non_finite_samples_without_changing_geometry() {
        let mut drag = MoveDragController::begin((240.0, 175.0), window(), 6.0).unwrap();
        assert_eq!(
            drag.update((f64::NAN, 175.0), Some(output()), 8),
            Some(DragUpdate::Pending)
        );
        assert_eq!(
            drag.update((248.0, 175.0), Some(output()), 8),
            Some(DragUpdate::Active {
                window: TileRect::new(208, 150, 800, 600).unwrap(),
                snap: None,
            })
        );
    }
}
