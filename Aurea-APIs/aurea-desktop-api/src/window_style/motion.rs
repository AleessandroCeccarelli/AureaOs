// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Window lifecycle and interaction motion policy.

use crate::appearance::{MotionRole, MotionStyle};

/// Motion defaults for shared window lifecycle and interaction effects.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowMotionPolicy {
    pub hover: MotionStyle,
    pub standard: MotionStyle,
    pub entrance: MotionStyle,
    pub exit: MotionStyle,
}

impl Default for WindowMotionPolicy {
    fn default() -> Self {
        Self {
            hover: MotionStyle { duration_ms: 120, easing: [0.2, 0.0, 0.0, 1.0] },
            standard: MotionStyle { duration_ms: 180, easing: [0.2, 0.0, 0.0, 1.0] },
            entrance: MotionStyle { duration_ms: 240, easing: [0.16, 1.0, 0.3, 1.0] },
            exit: MotionStyle { duration_ms: 180, easing: [0.4, 0.0, 1.0, 1.0] },
        }
    }
}

impl WindowMotionPolicy {
    /// Resolves the canonical duration/easing pair for a semantic motion role.
    pub fn style(self, role: MotionRole) -> MotionStyle {
        match role {
            MotionRole::Hover => self.hover,
            MotionRole::Standard => self.standard,
            MotionRole::Entrance => self.entrance,
            MotionRole::Exit => self.exit,
        }
    }

    pub fn is_valid(self) -> bool {
        self.hover.is_valid()
            && self.standard.is_valid()
            && self.entrance.is_valid()
            && self.exit.is_valid()
    }
}
