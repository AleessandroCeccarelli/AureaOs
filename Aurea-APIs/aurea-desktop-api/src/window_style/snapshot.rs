// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Aggregate snapshot joining the independently defined window policies.

use super::{
    behavior::WindowBehaviorPolicy,
    focus::WindowFocusStyle,
    motion::WindowMotionPolicy,
    shadow::{WindowElevation, WindowShadowStyle},
    surface::WindowSurfaceStyle,
};
use crate::{
    appearance::{AppearanceSnapshot, MotionStyle},
    backdrop::{BackdropPolicy, BackdropStyle},
};

/// Complete visual and interaction contract for top-level windows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowStyleSnapshot {
    /// Canonical system theme, palette and accessibility state.
    pub appearance: AppearanceSnapshot,
    pub behavior: WindowBehaviorPolicy,
    pub surface: WindowSurfaceStyle,
    pub backdrop: BackdropStyle,
    pub focus: WindowFocusStyle,
    pub motion: WindowMotionPolicy,
    pub floating_shadow: WindowShadowStyle,
    pub dialog_shadow: WindowShadowStyle,
}

impl Default for WindowStyleSnapshot {
    fn default() -> Self {
        Self {
            appearance: AppearanceSnapshot::default(),
            behavior: WindowBehaviorPolicy::default(),
            surface: WindowSurfaceStyle::default(),
            backdrop: BackdropStyle::default(),
            focus: WindowFocusStyle::default(),
            motion: WindowMotionPolicy::default(),
            floating_shadow: WindowShadowStyle::for_elevation(WindowElevation::Floating),
            dialog_shadow: WindowShadowStyle::for_elevation(WindowElevation::Dialog),
        }
    }
}

impl WindowStyleSnapshot {
    /// Applies system accessibility policy without changing window behavior.
    pub fn apply_accessibility(
        mut self,
        accessibility: &crate::accessibility::AccessibilitySnapshot,
    ) -> Self {
        self.appearance = self.appearance.apply_accessibility(accessibility);
        self.backdrop = BackdropPolicy {
            reduced_transparency: self.appearance.reduced_transparency,
            ..BackdropPolicy::default()
        }
        .resolve(self.backdrop);
        if self.appearance.reduced_motion {
            self.motion = WindowMotionPolicy {
                hover: MotionStyle {
                    duration_ms: 0,
                    easing: [0.0, 0.0, 1.0, 1.0],
                },
                standard: MotionStyle {
                    duration_ms: 0,
                    easing: [0.0, 0.0, 1.0, 1.0],
                },
                entrance: MotionStyle {
                    duration_ms: 0,
                    easing: [0.0, 0.0, 1.0, 1.0],
                },
                exit: MotionStyle {
                    duration_ms: 0,
                    easing: [0.0, 0.0, 1.0, 1.0],
                },
            };
        }
        self
    }

    pub fn is_valid(self) -> bool {
        self.surface.corner_radius.is_finite()
            && self.surface.corner_radius >= 0.0
            && self.surface.border_width.is_finite()
            && self.surface.border_width >= 0.0
            && self.backdrop.is_valid()
            && self.focus.border_width.is_finite()
            && self.focus.border_width >= 0.0
            && self.focus.corner_radius.is_finite()
            && self.focus.corner_radius >= 0.0
            && self.surface.shadow.is_valid()
            && self.floating_shadow.is_valid()
            && self.dialog_shadow.is_valid()
            && self.motion.is_valid()
    }
}
