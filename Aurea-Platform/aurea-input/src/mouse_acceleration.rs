// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Hardware-neutral planning for per-mouse pointer acceleration.

use aurea_desktop_api::input::{PointerAccelerationProfile, PointerSettings};

/// Acceleration capabilities observed from the active input backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MouseAccelerationCapabilities {
    pub adaptive: bool,
    pub flat: bool,
}

/// Current acceleration state reported by the backend.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MouseAccelerationState {
    pub profile: Option<PointerAccelerationProfile>,
    pub speed: f64,
}

/// Minimal changes needed to reconcile a device with its AureaOS preferences.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MouseAccelerationPlan {
    pub profile: Option<PointerAccelerationProfile>,
    pub speed: Option<f64>,
}

/// Computes a backend-independent acceleration update plan.
pub struct MouseAccelerationManager;

impl MouseAccelerationManager {
    pub fn plan(
        settings: PointerSettings,
        capabilities: MouseAccelerationCapabilities,
        current: MouseAccelerationState,
    ) -> MouseAccelerationPlan {
        let requested_profile = settings.profile();
        let supported = match requested_profile {
            PointerAccelerationProfile::Adaptive => capabilities.adaptive,
            PointerAccelerationProfile::Flat => capabilities.flat,
        };

        MouseAccelerationPlan {
            profile: (supported && current.profile != Some(requested_profile))
                .then_some(requested_profile),
            speed: ((current.speed - settings.speed()).abs() > f64::EPSILON)
                .then_some(settings.speed()),
        }
    }
}

#[cfg(test)]
#[path = "../tests/unit/mouse_acceleration_tests.rs"]
mod tests;
