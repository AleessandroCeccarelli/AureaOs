// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Desktop API
// Copyright (C) 2026 Alessandro Ceccarelli

//! Technology-independent touchpad gesture preferences.

/// Why a user-provided touchpad gesture profile was rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GestureProfileError {
    InvalidFingerCount,
    ConflictingHorizontalFingerCount,
    InvalidDistanceThreshold,
}

/// Per-touchpad desktop gesture policy, expressed in logical pixels.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct GestureProfile {
    pub workspace_swipe_fingers: u32,
    pub overview_swipe_fingers: u32,
    pub application_swipe_fingers: u32,
    pub horizontal_threshold: f64,
    pub vertical_threshold: f64,
}

impl Default for GestureProfile {
    fn default() -> Self {
        Self {
            workspace_swipe_fingers: 4,
            overview_swipe_fingers: 3,
            application_swipe_fingers: 3,
            horizontal_threshold: 48.0,
            vertical_threshold: 48.0,
        }
    }
}

impl GestureProfile {
    /// Validates finger assignments and finite, reachable gesture thresholds.
    pub fn validate(&self) -> Result<(), GestureProfileError> {
        let finger_counts = [
            self.workspace_swipe_fingers,
            self.overview_swipe_fingers,
            self.application_swipe_fingers,
        ];
        if finger_counts.iter().any(|count| !(1..=5).contains(count)) {
            return Err(GestureProfileError::InvalidFingerCount);
        }
        if self.workspace_swipe_fingers == self.application_swipe_fingers {
            return Err(GestureProfileError::ConflictingHorizontalFingerCount);
        }
        if !self.horizontal_threshold.is_finite()
            || !self.vertical_threshold.is_finite()
            || !(4.0..=500.0).contains(&self.horizontal_threshold)
            || !(4.0..=500.0).contains(&self.vertical_threshold)
        {
            return Err(GestureProfileError::InvalidDistanceThreshold);
        }
        Ok(())
    }
}
