// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Modular, technology-independent window style contracts.

mod behavior;
mod controller;
mod focus;
pub mod metrics;
mod motion;
mod shadow;
mod snapshot;
mod surface;

pub use behavior::WindowBehaviorPolicy;
pub use controller::{WindowStyleController, WindowStyleError, WindowStyleProvider};
pub use focus::WindowFocusStyle;
pub use metrics::*;
pub use motion::{
    WindowMotionPolicy, WindowMotionRect, WindowTransition, WindowTransitionFrame,
    WindowTransitionKind,
};
pub use shadow::{WindowElevation, WindowShadowStyle};
pub use snapshot::WindowStyleSnapshot;
pub use surface::WindowSurfaceStyle;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_window_style_is_valid_and_has_one_keyboard_focus_policy() {
        let style = WindowStyleSnapshot::default();
        assert!(style.is_valid());
        assert!(style.focus.enabled);
        assert!(style.behavior.single_global_keyboard_focus);
        assert!(style.behavior.focus_follows_keyboard_target);
    }

    #[test]
    fn controller_publishes_one_complete_snapshot_to_subscribers() {
        let controller = WindowStyleController::default();
        let receiver = controller.subscribe();
        assert_eq!(receiver.recv().unwrap(), WindowStyleSnapshot::default());

        let mut updated = WindowStyleSnapshot::default();
        updated.focus.border_width = 3.0;
        assert!(controller.publish(updated).unwrap());
        assert_eq!(receiver.recv().unwrap(), updated);
    }

    #[test]
    fn invalid_geometry_is_rejected_before_publication() {
        let controller = WindowStyleController::default();
        let mut invalid = WindowStyleSnapshot::default();
        invalid.focus.corner_radius = f32::NAN;
        assert_eq!(
            controller.publish(invalid),
            Err(WindowStyleError::InvalidStyle)
        );
    }

    #[test]
    fn reduced_motion_disables_all_window_transitions() {
        let style = WindowStyleSnapshot::default();
        let accessibility = crate::accessibility::AccessibilitySnapshot {
            reduce_motion: true,
            ..crate::accessibility::AccessibilitySnapshot::default()
        };
        let resolved = style.apply_accessibility(&accessibility);
        assert_eq!(resolved.motion.hover.duration_ms, 0);
        assert_eq!(resolved.motion.entrance.duration_ms, 0);
    }
}
