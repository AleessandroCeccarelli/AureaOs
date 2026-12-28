// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — aurea-input
// Copyright (C) 2026 Alessandro Ceccarelli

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
