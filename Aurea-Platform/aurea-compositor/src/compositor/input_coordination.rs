// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Bridges libinput provider lifecycles into the shared interaction coordinator.

use aurea_desktop_api::input::{InputDeviceId, InputDeviceKind, InputDeviceProvider};

use crate::input::{
    coordinator::{InputSource, InteractionKey, InteractionOwner},
    providers::{mouse::MouseSample, touchpad::TouchpadSample},
};
use smithay::utils::Point;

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
    /// Tracks a physical mouse/touchpad button as one owned interaction.
    /// The original hit-test owner is retained until the matching release;
    /// native wl_pointer delivery remains in the existing pointer handler.
    pub(crate) fn track_pointer_button(
        &mut self,
        device: InputDeviceId,
        physical_button: u32,
        logical_button: u32,
        pressed: bool,
    ) {
        let Some(descriptor) = self.pointing_devices().device(device) else {
            return;
        };
        let source = match descriptor.kind {
            InputDeviceKind::Mouse => InputSource::Mouse,
            InputDeviceKind::Touchpad => InputSource::Touchpad,
            _ => return,
        };
        let key = InteractionKey {
            device,
            // Keep each physical control independent even when several buttons
            // are mapped to the same logical wl_pointer button.
            sequence: u64::from(physical_button),
        };

        match source {
            InputSource::Mouse => {
                let sample = MouseSample::Button {
                    code: logical_button,
                    pressed,
                };
                tracing::trace!(device = device.0, ?sample, "Mouse provider button sample");
            }
            InputSource::Touchpad => {
                let sample = TouchpadSample::Button {
                    code: logical_button,
                    pressed,
                };
                tracing::trace!(
                    device = device.0,
                    ?sample,
                    "Touchpad provider button sample"
                );
            }
            _ => (),
        }

        if pressed {
            let location = self
                .seat
                .get_pointer()
                .map(|pointer| pointer.current_location())
                .unwrap_or_else(|| Point::from((0.0, 0.0)));
            let scene = crate::render::RenderScene::from_window_manager(&self.windowing.window_manager);
            let owner = if scene.surface_under(location).is_some() {
                InteractionOwner::Application
            } else {
                InteractionOwner::Desktop
            };
            if let Err(error) = self.pointing.interaction_coordinator.begin(key, source, owner) {
                tracing::trace!(
                    device = device.0,
                    physical_button,
                    logical_button,
                    ?error,
                    "Pointer button sequence already owned"
                );
            }
        } else if let Err(error) = self.pointing.interaction_coordinator.finish(key, source) {
            tracing::trace!(
                device = device.0,
                physical_button,
                logical_button,
                ?error,
                "Pointer button release had no coordinator owner"
            );
        }
    }

    /// Registers a native pointer motion sample with the owning provider.
    /// Motion is observational: it never changes the owner of a pressed button.
    pub(crate) fn track_pointer_motion(
        &mut self,
        device: InputDeviceId,
        delta: (f64, f64),
        unaccelerated_delta: (f64, f64),
    ) {
        let Some(descriptor) = self.pointing_devices().device(device) else {
            return;
        };
        let source = match descriptor.kind {
            InputDeviceKind::Mouse => InputSource::Mouse,
            InputDeviceKind::Touchpad => InputSource::Touchpad,
            _ => return,
        };
        // Keep both libinput's accelerated and raw deltas available to policy;
        // native pointer delivery continues to use the original event values.
        let active = self.pointing.interaction_coordinator.active_count();
        match source {
            InputSource::Mouse => {
                let sample = MouseSample::Motion {
                    delta_x: delta.0,
                    delta_y: delta.1,
                };
                tracing::trace!(
                    device = device.0,
                    ?sample,
                    raw_delta_x = unaccelerated_delta.0,
                    raw_delta_y = unaccelerated_delta.1,
                    active_sequences = active,
                    "Mouse provider motion sample"
                );
            }
            InputSource::Touchpad => {
                let sample = TouchpadSample::PointerMotion {
                    delta_x: delta.0,
                    delta_y: delta.1,
                };
                tracing::trace!(
                    device = device.0,
                    ?sample,
                    raw_delta_x = unaccelerated_delta.0,
                    raw_delta_y = unaccelerated_delta.1,
                    active_sequences = active,
                    "Touchpad provider motion sample"
                );
            }
            _ => (),
        }
    }

    /// Identifies a scroll sample at the provider boundary without changing
    /// its native axis source, direction, or high-resolution deltas.
    pub(crate) fn track_pointer_scroll(
        &self,
        device: InputDeviceId,
        delta_x: f64,
        delta_y: f64,
        horizontal_v120: Option<f64>,
        vertical_v120: Option<f64>,
        scroll_source: crate::input::providers::ScrollSource,
        horizontal_direction: crate::input::providers::ScrollDirection,
        vertical_direction: crate::input::providers::ScrollDirection,
    ) {
        let Some(descriptor) = self.pointing_devices().device(device) else {
            return;
        };
        let source = match descriptor.kind {
            InputDeviceKind::Mouse => InputSource::Mouse,
            InputDeviceKind::Touchpad => InputSource::Touchpad,
            _ => return,
        };
        match source {
            InputSource::Mouse => {
                let sample = MouseSample::Scroll {
                    delta_x,
                    delta_y,
                    horizontal_v120,
                    vertical_v120,
                    source: scroll_source,
                    horizontal_direction,
                    vertical_direction,
                };
                tracing::trace!(device = device.0, ?sample, "Mouse provider scroll sample");
            }
            InputSource::Touchpad => {
                let sample = TouchpadSample::Scroll {
                    delta_x,
                    delta_y,
                    horizontal_v120,
                    vertical_v120,
                    source: scroll_source,
                    horizontal_direction,
                    vertical_direction,
                };
                tracing::trace!(
                    device = device.0,
                    ?sample,
                    "Touchpad provider scroll sample"
                );
            }
            _ => (),
        }
    }

    /// Starts the proximity lifetime for one physical pen provider.
    /// The tablet-tool protocol remains the sole client-facing pen stream.
    pub(crate) fn begin_pen_proximity(&mut self, device: InputDeviceId, sequence: u64) {
        let key = InteractionKey { device, sequence };
        if let Err(error) =
            self.pointing.interaction_coordinator
                .begin(key, InputSource::Pen, InteractionOwner::System)
        {
            tracing::trace!(
                device = device.0,
                ?error,
                "Pen proximity already has an owner"
            );
        }
    }

    /// Ends the proximity lifetime when the active tool leaves the tablet.
    pub(crate) fn finish_pen_proximity(&mut self, device: InputDeviceId, sequence: u64) {
        let key = InteractionKey { device, sequence };
        if let Err(error) = self.pointing.interaction_coordinator.finish(key, InputSource::Pen) {
            tracing::trace!(
                device = device.0,
                ?error,
                "Pen proximity ended without an active owner"
            );
        }
    }

    /// Validates a pen sample against its active physical-device sequence.
    pub(crate) fn update_pen_proximity(&self, device: InputDeviceId, sequence: u64) {
        let key = InteractionKey { device, sequence };
        if let Err(error) = self.pointing.interaction_coordinator.update(key, InputSource::Pen) {
            tracing::trace!(
                device = device.0,
                ?error,
                "Ignored pen sample outside active proximity"
            );
        }
    }

    /// Starts a pen tip-contact sequence with the owner selected at contact-down.
    pub(crate) fn begin_pen_contact(
        &mut self,
        device: InputDeviceId,
        sequence: u64,
        owner: InteractionOwner,
    ) {
        let key = InteractionKey { device, sequence };
        if let Err(error) = self
            .interaction_coordinator
            .begin(key, InputSource::Pen, owner)
        {
            tracing::trace!(
                device = device.0,
                ?error,
                "Pen tip contact already has an owner"
            );
        }
    }

    /// Ends the matching pen tip-contact sequence without changing proximity.
    pub(crate) fn finish_pen_contact(&mut self, device: InputDeviceId, sequence: u64) {
        let key = InteractionKey { device, sequence };
        if let Err(error) = self.pointing.interaction_coordinator.finish(key, InputSource::Pen) {
            tracing::trace!(
                device = device.0,
                ?error,
                "Pen tip contact ended without an owner"
            );
        }
    }

    /// Claims a touchpad gesture before its first update. The recognizer owns
    /// the system gesture sequence; native libinput/Smithay delivery continues
    /// through the existing handlers without being synthesized or duplicated.
    pub(crate) fn begin_touchpad_gesture(
        &mut self,
        device: InputDeviceId,
        gesture: TouchpadGesture,
        sample: TouchpadSample,
    ) -> bool {
        tracing::trace!(
            device = device.0,
            ?gesture,
            ?sample,
            "Touchpad provider gesture began"
        );
        let key = InteractionKey {
            device,
            sequence: gesture.sequence(),
        };
        match self.pointing.interaction_coordinator.begin(
            key,
            InputSource::Touchpad,
            InteractionOwner::System,
        ) {
            Ok(()) => true,
            Err(error) => {
                tracing::debug!(
                    device = device.0,
                    ?gesture,
                    ?error,
                    "Touchpad gesture could not claim coordinator sequence"
                );
                false
            }
        }
    }

    /// Rolls back a coordinator reservation when Smithay rejects the native gesture.
    pub(crate) fn cancel_touchpad_gesture(
        &mut self,
        device: InputDeviceId,
        gesture: TouchpadGesture,
    ) {
        let key = InteractionKey {
            device,
            sequence: gesture.sequence(),
        };
        if let Err(error) = self
            .interaction_coordinator
            .finish(key, InputSource::Touchpad)
        {
            tracing::debug!(
                device = device.0,
                ?gesture,
                ?error,
                "Touchpad gesture reservation rollback failed"
            );
        }
    }

    /// Validates each update against the original touchpad-owned sequence.
    pub(crate) fn update_touchpad_gesture(
        &self,
        device: InputDeviceId,
        gesture: TouchpadGesture,
        sample: TouchpadSample,
    ) -> bool {
        tracing::trace!(
            device = device.0,
            ?gesture,
            ?sample,
            "Touchpad provider gesture sample"
        );
        let key = InteractionKey {
            device,
            sequence: gesture.sequence(),
        };
        match self
            .interaction_coordinator
            .update(key, InputSource::Touchpad)
        {
            Ok(_) => true,
            Err(error) => {
                tracing::trace!(
                    device = device.0,
                    ?gesture,
                    ?error,
                    "Ignored unowned touchpad gesture update"
                );
                false
            }
        }
    }

    /// Releases the sequence on normal completion or cancellation.
    pub(crate) fn finish_touchpad_gesture(
        &mut self,
        device: InputDeviceId,
        gesture: TouchpadGesture,
        cancelled: bool,
    ) {
        let sample = TouchpadSample::GestureEnd { cancelled };
        tracing::trace!(
            device = device.0,
            ?gesture,
            ?sample,
            "Touchpad provider gesture ended"
        );
        let key = InteractionKey {
            device,
            sequence: gesture.sequence(),
        };
        if let Err(error) = self
            .interaction_coordinator
            .finish(key, InputSource::Touchpad)
        {
            tracing::trace!(
                device = device.0,
                ?gesture,
                ?error,
                "Touchpad gesture ended without an active coordinator sequence"
            );
        }
    }
}
