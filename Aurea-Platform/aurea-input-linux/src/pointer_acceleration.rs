// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Linux Input Backend
// Copyright (C) 2026 Alessandro Ceccarelli

//! Applies AureaOS pointer acceleration policy through native libinput.

use aurea_desktop_api::input::pointer::{
    PointerAccelerationProfile as AccelerationProfile, PointerSettings,
};
use input::{AccelProfile, Device};

/// Applies the backend-independent acceleration plan without resetting unchanged values.
pub fn configure_pointer_acceleration(device: &mut Device, settings: PointerSettings) {
    if !device.config_accel_is_available() {
        return;
    }

    let supported = device.config_accel_profiles();
    let capabilities = aurea_input::MouseAccelerationCapabilities {
        adaptive: supported.contains(&AccelProfile::Adaptive),
        flat: supported.contains(&AccelProfile::Flat),
    };
    let current_profile = device
        .config_accel_profile()
        .and_then(|profile| match profile {
            AccelProfile::Adaptive => Some(AccelerationProfile::Adaptive),
            AccelProfile::Flat => Some(AccelerationProfile::Flat),
            _ => None,
        });
    let plan = aurea_input::MouseAccelerationManager::plan(
        settings,
        capabilities,
        aurea_input::MouseAccelerationState {
            profile: current_profile,
            speed: device.config_accel_speed(),
        },
    );

    if let Some(profile) = plan.profile {
        let requested = match profile {
            AccelerationProfile::Adaptive => AccelProfile::Adaptive,
            AccelerationProfile::Flat => AccelProfile::Flat,
        };
        if let Err(error) = device.config_accel_set_profile(requested) {
            eprintln!(
                "AureaOS: could not set pointer acceleration profile for {}: {error:?}",
                device.name()
            );
        }
    }

    if let Some(speed) = plan.speed
        && let Err(error) = device.config_accel_set_speed(speed)
    {
        eprintln!(
            "AureaOS: could not set pointer acceleration speed for {}: {error:?}",
            device.name()
        );
    }
}
