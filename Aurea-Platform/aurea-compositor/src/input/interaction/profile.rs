// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Default gesture bindings and validation boundaries.

use super::{PointingGesture, PointingInteraction};

/// A configurable gesture-to-desktop-action binding.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GestureBinding {
    pub fingers: u32,
    pub interaction: PointingInteraction,
}

/// Why a user-provided gesture profile was rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GestureProfileError {
    InvalidFingerCount,
    InvalidDistanceThreshold,
    InvalidPinchThreshold,
}

/// AureaOS default desktop gesture policy.
#[derive(Debug, Clone, PartialEq)]
pub struct GestureProfile {
    pub workspace_swipe_fingers: u32,
    pub overview_pinch_fingers: u32,
    pub overview_swipe_fingers: u32,
    pub application_swipe_fingers: u32,
    pub horizontal_threshold: f64,
    pub vertical_threshold: f64,
    pub pinch_scale_threshold: f64,
}

impl Default for GestureProfile {
    fn default() -> Self {
        Self {
            workspace_swipe_fingers: 4,
            overview_pinch_fingers: 4,
            overview_swipe_fingers: 3,
            application_swipe_fingers: 3,
            horizontal_threshold: 48.0,
            vertical_threshold: 48.0,
            pinch_scale_threshold: 0.08,
        }
    }
}

impl GestureProfile {
    /// Validates a profile before it can replace the active interaction policy.
    ///
    /// Finger counts are limited to the range exposed by common touchpads.
    /// Distance thresholds are logical pixels and are bounded to prevent
    /// accidental gestures from tiny values or effectively unreachable ones.
    pub fn validate(&self) -> Result<(), GestureProfileError> {
        let finger_counts = [
            self.workspace_swipe_fingers,
            self.overview_pinch_fingers,
            self.overview_swipe_fingers,
            self.application_swipe_fingers,
        ];
        if finger_counts.iter().any(|count| !(1..=5).contains(count)) {
            return Err(GestureProfileError::InvalidFingerCount);
        }
        if !self.horizontal_threshold.is_finite()
            || !self.vertical_threshold.is_finite()
            || !(4.0..=500.0).contains(&self.horizontal_threshold)
            || !(4.0..=500.0).contains(&self.vertical_threshold)
        {
            return Err(GestureProfileError::InvalidDistanceThreshold);
        }
        if !self.pinch_scale_threshold.is_finite()
            || !(0.01..=0.95).contains(&self.pinch_scale_threshold)
        {
            return Err(GestureProfileError::InvalidPinchThreshold);
        }
        Ok(())
    }

    /// Resolves a completed gesture into a desktop-level semantic action.
    pub fn resolve(&self, gesture: PointingGesture) -> Option<PointingInteraction> {
        match gesture {
            PointingGesture::Swipe {
                fingers,
                delta_x,
                delta_y,
            } if fingers == self.workspace_swipe_fingers
                && delta_x.is_finite()
                && delta_y.is_finite()
                && delta_x.abs() >= self.horizontal_threshold
                && delta_x.abs() > delta_y.abs() =>
            {
                if delta_x.is_sign_negative() {
                    Some(PointingInteraction::NextWorkspace)
                } else {
                    Some(PointingInteraction::PreviousWorkspace)
                }
            }
            PointingGesture::Swipe {
                fingers,
                delta_x,
                delta_y,
            } if fingers == self.overview_swipe_fingers
                && delta_x.is_finite()
                && delta_y.is_finite()
                && delta_y.abs() >= self.vertical_threshold
                && delta_y.abs() > delta_x.abs()
                && delta_y.is_sign_negative() =>
            {
                Some(PointingInteraction::Overview)
            }
            PointingGesture::Swipe {
                fingers,
                delta_x,
                delta_y,
            } if fingers == self.overview_swipe_fingers
                && delta_x.is_finite()
                && delta_y.is_finite()
                && delta_y >= self.vertical_threshold
                && delta_y.abs() > delta_x.abs() =>
            {
                Some(PointingInteraction::ShowDesktop)
            }
            PointingGesture::Swipe {
                fingers,
                delta_x,
                delta_y,
            } if fingers == self.application_swipe_fingers
                && delta_x.is_finite()
                && delta_y.is_finite()
                && delta_x.abs() >= self.horizontal_threshold
                && delta_x.abs() > delta_y.abs() =>
            {
                if delta_x.is_sign_negative() {
                    Some(PointingInteraction::NextApplication)
                } else {
                    Some(PointingInteraction::PreviousApplication)
                }
            }
            PointingGesture::Pinch { fingers, scale, .. }
                if fingers == self.overview_pinch_fingers
                    && scale.is_finite()
                    && (scale - 1.0).abs() >= self.pinch_scale_threshold =>
            {
                Some(PointingInteraction::Overview)
            }
            _ => None,
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/input/interaction/profile_tests.rs"]
mod tests;
