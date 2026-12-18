// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bridges libinput provider lifecycles into the shared interaction coordinator.

use aurea_desktop_api::input::InputDeviceId;

use crate::input::coordinator::{InteractionKey, InteractionOwner, InputSource};

use super::AureaCompositor;

/// Stable, device-local namespaces for independent touchpad gesture sequences.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TouchpadGesture {
    Swipe,
    Pinch,
    Hold,
}

impl TouchpadGesture {
    const fn sequence(self) -> u64 {
        match self {
            Self::Swipe => u64::MAX - 1,
            Self::Pinch => u64::MAX - 2,
            Self::Hold => u64::MAX - 3,
        }
    }
}

impl AureaCompositor {
    /// Claims a touchpad gesture before its first update. The recognizer owns
    /// the system gesture sequence; native libinput/Smithay delivery continues
    /// through the existing handlers without being synthesized or duplicated.
    pub(crate) fn begin_touchpad_gesture(
        &mut self,
        device: InputDeviceId,
        gesture: TouchpadGesture,
    ) {
        let key = InteractionKey {
            device,
            sequence: gesture.sequence(),
        };
        if let Err(error) =
            self.interaction_coordinator
                .begin(key, InputSource::Touchpad, InteractionOwner::System)
        {
            tracing::debug!(device = device.0, ?gesture, ?error, "Touchpad gesture could not claim coordinator sequence");
        }
    }

    /// Validates each update against the original touchpad-owned sequence.
    pub(crate) fn update_touchpad_gesture(
        &self,
        device: InputDeviceId,
        gesture: TouchpadGesture,
    ) {
        let key = InteractionKey {
            device,
            sequence: gesture.sequence(),
        };
        if let Err(error) = self.interaction_coordinator.update(key, InputSource::Touchpad) {
            tracing::trace!(device = device.0, ?gesture, ?error, "Ignored unowned touchpad gesture update");
        }
    }

    /// Releases the sequence on normal completion or cancellation.
    pub(crate) fn finish_touchpad_gesture(
        &mut self,
        device: InputDeviceId,
        gesture: TouchpadGesture,
    ) {
        let key = InteractionKey {
            device,
            sequence: gesture.sequence(),
        };
        if let Err(error) = self.interaction_coordinator.finish(key, InputSource::Touchpad) {
            tracing::trace!(device = device.0, ?gesture, ?error, "Touchpad gesture ended without an active coordinator sequence");
        }
    }
}
