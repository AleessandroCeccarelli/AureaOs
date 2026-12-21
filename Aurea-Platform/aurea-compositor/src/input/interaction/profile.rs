// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Default gesture bindings and validation boundaries.

use super::{PointingGesture, PointingInteraction};

use aurea_desktop_api::input::{GestureProfile, GestureProfileError};

/// A configurable gesture-to-desktop-action binding.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GestureBinding {
    pub fingers: u32,
    pub interaction: PointingInteraction,
}

/// Resolves a completed gesture into a desktop-level semantic action.
pub(crate) fn resolve_gesture_profile(
    profile: &GestureProfile,
    gesture: PointingGesture,
) -> Option<PointingInteraction> {
        match gesture {
            PointingGesture::Swipe {
                fingers,
                delta_x,
                delta_y,
            } if fingers == profile.workspace_swipe_fingers
                && delta_x.is_finite()
                && delta_y.is_finite()
                && delta_x.abs() >= profile.horizontal_threshold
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
            } if fingers == profile.overview_swipe_fingers
                && delta_x.is_finite()
                && delta_y.is_finite()
                && delta_y.abs() >= profile.vertical_threshold
                && delta_y.abs() > delta_x.abs()
                && delta_y.is_sign_negative() =>
            {
                Some(PointingInteraction::Overview)
            }
            PointingGesture::Swipe {
                fingers,
                delta_x,
                delta_y,
            } if fingers == profile.overview_swipe_fingers
                && delta_x.is_finite()
                && delta_y.is_finite()
                && delta_y >= profile.vertical_threshold
                && delta_y.abs() > delta_x.abs() =>
            {
                Some(PointingInteraction::ShowDesktop)
            }
            PointingGesture::Swipe {
                fingers,
                delta_x,
                delta_y,
            } if fingers == profile.application_swipe_fingers
                && delta_x.is_finite()
                && delta_y.is_finite()
                && delta_x.abs() >= profile.horizontal_threshold
                && delta_x.abs() > delta_y.abs() =>
            {
                if delta_x.is_sign_negative() {
                    Some(PointingInteraction::NextApplication)
                } else {
                    Some(PointingInteraction::PreviousApplication)
                }
            }
            _ => None,
        }
}

#[cfg(test)]
#[path = "../../../tests/unit/input/interaction/profile_tests.rs"]
mod tests;
