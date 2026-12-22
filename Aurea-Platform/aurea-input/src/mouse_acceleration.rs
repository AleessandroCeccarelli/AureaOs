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
mod tests {
    use super::*;

    fn settings(profile: PointerAccelerationProfile, speed: f64) -> PointerSettings {
        PointerSettings::new(profile, speed, false).unwrap()
    }

    fn capabilities(adaptive: bool, flat: bool) -> MouseAccelerationCapabilities {
        MouseAccelerationCapabilities { adaptive, flat }
    }

    #[test]
    fn requests_supported_profile_and_changed_speed() {
        let plan = MouseAccelerationManager::plan(
            settings(PointerAccelerationProfile::Flat, 0.6),
            capabilities(true, true),
            MouseAccelerationState {
                profile: Some(PointerAccelerationProfile::Adaptive),
                speed: 0.0,
            },
        );
        assert_eq!(plan.profile, Some(PointerAccelerationProfile::Flat));
        assert_eq!(plan.speed, Some(0.6));
    }

    #[test]
    fn leaves_unsupported_profile_unchanged_but_updates_speed() {
        let plan = MouseAccelerationManager::plan(
            settings(PointerAccelerationProfile::Flat, -0.3),
            capabilities(true, false),
            MouseAccelerationState {
                profile: Some(PointerAccelerationProfile::Adaptive),
                speed: 0.0,
            },
        );
        assert_eq!(plan.profile, None);
        assert_eq!(plan.speed, Some(-0.3));
    }

    #[test]
    fn emits_no_changes_when_device_already_matches() {
        let plan = MouseAccelerationManager::plan(
            settings(PointerAccelerationProfile::Adaptive, 0.25),
            capabilities(true, true),
            MouseAccelerationState {
                profile: Some(PointerAccelerationProfile::Adaptive),
                speed: 0.25,
            },
        );
        assert_eq!(plan.profile, None);
        assert_eq!(plan.speed, None);
    }

    #[test]
    fn does_not_request_unsupported_profile_or_change_equal_speed() {
        let plan = MouseAccelerationManager::plan(
            settings(PointerAccelerationProfile::Flat, 0.0),
            capabilities(false, false),
            MouseAccelerationState {
                profile: None,
                speed: 0.0,
            },
        );
        assert_eq!(plan.profile, None);
        assert_eq!(plan.speed, None);
    }
}
