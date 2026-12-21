// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Per-device coordinator for normalized pointing gestures.

use std::collections::{HashMap, VecDeque};

use aurea_desktop_api::input::InputDeviceId;

use super::{PointingGesture, PointingInteraction, resolve_gesture_profile};
use aurea_desktop_api::input::{GestureProfile, GestureProfileError};

/// Maximum number of completed interactions waiting for the compositor.
const MAX_PENDING_INTERACTIONS: usize = 64;

#[derive(Debug, Clone, Copy)]
enum ActiveGesture {
    Swipe {
        fingers: u32,
        delta_x: f64,
        delta_y: f64,
    },
    Pinch {
        fingers: u32,
        scale: f64,
        rotation: f64,
    },
    Hold {
        fingers: u32,
    },
}

/// Resolves provider gestures and queues semantic desktop intents.
///
/// Active sequences are isolated by stable device identity, so events from
/// multiple touchpads cannot overwrite one another.
#[derive(Debug, Clone, Default)]
pub struct InteractionEngine {
    profile: GestureProfile,
    device_profiles: HashMap<InputDeviceId, GestureProfile>,
    active: HashMap<InputDeviceId, ActiveGesture>,
    pending: VecDeque<(InputDeviceId, PointingInteraction)>,
}

impl InteractionEngine {
    /// Creates an interaction engine with AureaOS default bindings.
    pub fn new() -> Self {
        Self::default()
    }

    /// Replaces the active gesture policy only after validating all thresholds.
    ///
    /// An invalid settings update leaves the last known-good profile active.
    pub fn set_profile(&mut self, profile: GestureProfile) -> Result<(), GestureProfileError> {
        profile.validate()?;
        self.profile = profile;
        Ok(())
    }

    /// Returns the current default gesture policy.
    pub fn profile(&self) -> &GestureProfile {
        &self.profile
    }

    /// Sets a validated gesture policy for one physical touchpad.
    ///
    /// The profile is keyed by the session device ID in memory. Durable
    /// settings must be keyed by the descriptor's privacy-preserving physical
    /// identity and restored by the trusted settings service after discovery.
    pub fn set_device_profile(
        &mut self,
        device: InputDeviceId,
        profile: GestureProfile,
    ) -> Result<(), GestureProfileError> {
        profile.validate()?;
        self.device_profiles.insert(device, profile);
        Ok(())
    }

    /// Returns the effective policy for a device, falling back to defaults.
    pub fn device_profile(&self, device: InputDeviceId) -> &GestureProfile {
        self.device_profiles.get(&device).unwrap_or(&self.profile)
    }

    /// Starts a swipe sequence for one physical device.
    pub fn begin_swipe(&mut self, device: InputDeviceId, fingers: u32) {
        self.active.insert(
            device,
            ActiveGesture::Swipe {
                fingers,
                delta_x: 0.0,
                delta_y: 0.0,
            },
        );
    }

    /// Adds a finite movement sample to that device's active swipe.
    pub fn update_swipe(&mut self, device: InputDeviceId, delta_x: f64, delta_y: f64) {
        if !delta_x.is_finite() || !delta_y.is_finite() {
            return;
        }
        if let Some(ActiveGesture::Swipe {
            delta_x: total_x,
            delta_y: total_y,
            ..
        }) = self.active.get_mut(&device)
        {
            *total_x += delta_x;
            *total_y += delta_y;
        }
    }

    /// Completes or discards one device's swipe sequence.
    pub fn end_swipe(&mut self, device: InputDeviceId, cancelled: bool) {
        let Some(ActiveGesture::Swipe {
            fingers,
            delta_x,
            delta_y,
        }) = self.active.get(&device).copied()
        else {
            return;
        };
        self.active.remove(&device);
        if !cancelled {
            self.resolve_and_queue(
                device,
                PointingGesture::Swipe {
                    fingers,
                    delta_x,
                    delta_y,
                },
            );
        }
    }

    /// Starts a pinch sequence for one physical device.
    pub fn begin_pinch(&mut self, device: InputDeviceId, fingers: u32) {
        self.active.insert(
            device,
            ActiveGesture::Pinch {
                fingers,
                scale: 1.0,
                rotation: 0.0,
            },
        );
    }

    /// Updates scale and rotation for that device's active pinch.
    pub fn update_pinch(&mut self, device: InputDeviceId, scale: f64, rotation: f64) {
        if !scale.is_finite() || !rotation.is_finite() {
            return;
        }
        if let Some(ActiveGesture::Pinch {
            scale: total_scale,
            rotation: total_rotation,
            ..
        }) = self.active.get_mut(&device)
        {
            *total_scale = scale;
            *total_rotation += rotation;
        }
    }

    /// Completes or discards one device's pinch sequence.
    pub fn end_pinch(&mut self, device: InputDeviceId, cancelled: bool) {
        let Some(ActiveGesture::Pinch {
            fingers,
            scale,
            rotation,
        }) = self.active.get(&device).copied()
        else {
            return;
        };
        self.active.remove(&device);
        if !cancelled {
            self.resolve_and_queue(
                device,
                PointingGesture::Pinch {
                    fingers,
                    scale,
                    rotation,
                },
            );
        }
    }

    /// Starts a hold sequence for one physical device.
    pub fn begin_hold(&mut self, device: InputDeviceId, fingers: u32) {
        self.active.insert(device, ActiveGesture::Hold { fingers });
    }

    /// Completes or discards one device's hold sequence.
    pub fn end_hold(&mut self, device: InputDeviceId, cancelled: bool) {
        let Some(ActiveGesture::Hold { fingers }) = self.active.get(&device).copied() else {
            return;
        };
        self.active.remove(&device);
        if !cancelled {
            self.resolve_and_queue(device, PointingGesture::Hold { fingers });
        }
    }

    /// Clears all active sequences when a device disconnects.
    pub fn remove_device(&mut self, device: InputDeviceId) {
        self.active.remove(&device);
        self.device_profiles.remove(&device);
        self.pending.retain(|(source, _)| *source != device);
    }

    /// Returns and removes the next pending desktop interaction.
    pub fn take_pending_interaction(&mut self) -> Option<PointingInteraction> {
        self.pending.pop_front().map(|(_, interaction)| interaction)
    }

    /// Converts a standalone normalized gesture using the default policy.
    pub fn resolve(&self, gesture: PointingGesture) -> Option<PointingInteraction> {
        resolve_gesture_profile(&self.profile, gesture)
    }

    /// Resolves a gesture using the physical device's policy when configured.
    pub fn resolve_for(
        &self,
        device: InputDeviceId,
        gesture: PointingGesture,
    ) -> Option<PointingInteraction> {
        resolve_gesture_profile(self.device_profile(device), gesture)
    }

    fn resolve_and_queue(&mut self, device: InputDeviceId, gesture: PointingGesture) {
        if let Some(interaction) = self.resolve_for(device, gesture) {
            if self.pending.len() == MAX_PENDING_INTERACTIONS {
                self.pending.pop_front();
            }
            self.pending.push_back((device, interaction));
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/input/interaction/engine_tests.rs"]
mod tests;
