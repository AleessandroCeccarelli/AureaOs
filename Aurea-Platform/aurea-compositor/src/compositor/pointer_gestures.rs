// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Forward normalized libinput gestures to Wayland pointer-gestures clients.

use smithay::{
    input::pointer::{
        GestureHoldBeginEvent, GestureHoldEndEvent, GesturePinchBeginEvent, GesturePinchEndEvent,
        GesturePinchUpdateEvent, GestureSwipeBeginEvent, GestureSwipeEndEvent,
        GestureSwipeUpdateEvent,
    },
    utils::SERIAL_COUNTER,
};

use aurea_desktop_api::desktop_interaction::{DesktopInteraction, DesktopPosition};

use super::AureaCompositor;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PointerGestureKind {
    Swipe,
    Pinch,
    Hold,
}

#[derive(Debug, Clone, Copy, Default)]
pub(super) struct PointerGestureOwner(
    Option<(aurea_desktop_api::input::InputDeviceId, PointerGestureKind)>,
);

impl PointerGestureOwner {
    fn begin(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
        kind: PointerGestureKind,
    ) -> bool {
        match self.0 {
            None => {
                self.0 = Some((device, kind));
                true
            }
            Some(_) => false,
        }
    }

    fn owns(
        &self,
        device: aurea_desktop_api::input::InputDeviceId,
        kind: PointerGestureKind,
    ) -> bool {
        self.0 == Some((device, kind))
    }

    fn end(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
        kind: PointerGestureKind,
    ) -> bool {
        if !self.owns(device, kind) {
            return false;
        }
        self.0 = None;
        true
    }

    fn take(&mut self) -> Option<(aurea_desktop_api::input::InputDeviceId, PointerGestureKind)> {
        self.0.take()
    }

    fn take_device(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
    ) -> Option<PointerGestureKind> {
        if self.0.is_some_and(|(owner, _)| owner == device) {
            self.0.take().map(|(_, kind)| kind)
        } else {
            None
        }
    }
}

impl AureaCompositor {
    /// Cancels the active Wayland gesture stream when the native session pauses.
    ///
    /// A VT switch can interrupt libinput without delivering the matching end
    /// event. Clear both the semantic gesture accumulator and protocol stream.
    #[cfg(feature = "drm")]
    pub(crate) fn cancel_active_pointer_gesture(&mut self, time: u32) {
        if let Some((device, kind)) = self.pointer_gesture_owner.take() {
            self.cancel_pointer_gesture(device, kind, time);
        }
    }

    /// Cancels an unfinished gesture before its physical device is unregistered.
    pub(crate) fn clear_pointing_device_state(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
        time: u32,
    ) {
        if let Some(kind) = self.pointer_gesture_owner.take_device(device) {
            self.cancel_pointer_gesture(device, kind, time);
        }
        self.remove_pointing_device_state(device);
    }

    fn cancel_pointer_gesture(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
        kind: PointerGestureKind,
        time: u32,
    ) {
        match kind {
            PointerGestureKind::Swipe => self.pointing.interaction_engine.end_swipe(device, true),
            PointerGestureKind::Pinch => self.pointing.interaction_engine.end_pinch(device, true),
            PointerGestureKind::Hold => self.pointing.interaction_engine.end_hold(device, true),
        }

        let Some(pointer) = self.seat.get_pointer() else {
            return;
        };
        let serial = SERIAL_COUNTER.next_serial();
        match kind {
            PointerGestureKind::Swipe => pointer.gesture_swipe_end(
                self,
                &GestureSwipeEndEvent {
                    serial,
                    time,
                    cancelled: true,
                },
            ),
            PointerGestureKind::Pinch => pointer.gesture_pinch_end(
                self,
                &GesturePinchEndEvent {
                    serial,
                    time,
                    cancelled: true,
                },
            ),
            PointerGestureKind::Hold => pointer.gesture_hold_end(
                self,
                &GestureHoldEndEvent {
                    serial,
                    time,
                    cancelled: true,
                },
            ),
        }
        pointer.frame(self);
    }

    fn publish_completed_interactions(&mut self) {
        while let Some(interaction) = self.pointing.interaction_engine.take_pending_interaction() {
            let desktop_interaction = match interaction {
                crate::input::interaction::PointingInteraction::PreviousWorkspace => {
                    let current = self.active_workspace();
                    let previous = (current + self.windowing.window_manager.workspace_count() - 1)
                        % self.windowing.window_manager.workspace_count();
                    self.switch_workspace(previous);
                    None
                }
                crate::input::interaction::PointingInteraction::NextWorkspace => {
                    let current = self.active_workspace();
                    let next = (current + 1) % self.windowing.window_manager.workspace_count();
                    self.switch_workspace(next);
                    None
                }
                crate::input::interaction::PointingInteraction::PreviousApplication => {
                    self.switch_application(false);
                    None
                }
                crate::input::interaction::PointingInteraction::NextApplication => {
                    self.switch_application(true);
                    None
                }
                crate::input::interaction::PointingInteraction::ShowDesktop => {
                    self.toggle_show_desktop();
                    None
                }
                crate::input::interaction::PointingInteraction::Overview => {
                    Some(DesktopInteraction::ShowOverview)
                }
                crate::input::interaction::PointingInteraction::AppExpose => {
                    Some(DesktopInteraction::ShowAppExpose)
                }
                crate::input::interaction::PointingInteraction::ContextMenu => {
                    self.seat.get_pointer().map(|pointer| {
                        let location = pointer.current_location();
                        DesktopInteraction::ShowContextMenu {
                            position: DesktopPosition {
                                x: location.x.round() as i32,
                                y: location.y.round() as i32,
                            },
                        }
                    })
                }
            };
            if let Some(desktop_interaction) = desktop_interaction
                && self.desktop_interactions.send(desktop_interaction).is_err()
            {
                tracing::debug!("Shell interaction receiver is no longer available");
                break;
            }
        }
    }

    /// Starts semantic swipe handling and, when present, notifies the focused Wayland client.
    pub fn handle_swipe_begin(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
        fingers: u32,
        time: u32,
    ) -> bool {
        if fingers == 0 {
            return false;
        }
        if !self
            .pointer_gesture_owner
            .begin(device, PointerGestureKind::Swipe)
        {
            return false;
        }
        self.pointing.interaction_engine.begin_swipe(device, fingers);
        let Some(pointer) = self.seat.get_pointer() else {
            return true;
        };
        pointer.gesture_swipe_begin(
            self,
            &GestureSwipeBeginEvent {
                serial: SERIAL_COUNTER.next_serial(),
                time,
                fingers,
            },
        );
        pointer.frame(self);
        true
    }

    /// Sends a touchpad swipe update to the focused Wayland client.
    pub fn handle_swipe_update(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
        delta_x: f64,
        delta_y: f64,
        time: u32,
    ) {
        if !delta_x.is_finite() || !delta_y.is_finite() {
            return;
        }
        if !self
            .pointer_gesture_owner
            .owns(device, PointerGestureKind::Swipe)
        {
            return;
        }
        self.pointing.interaction_engine
            .update_swipe(device, delta_x, delta_y);
        let Some(pointer) = self.seat.get_pointer() else {
            return;
        };
        pointer.gesture_swipe_update(
            self,
            &GestureSwipeUpdateEvent {
                time,
                delta: (delta_x, delta_y).into(),
            },
        );
        pointer.frame(self);
    }

    /// Sends a touchpad swipe-end event to the focused Wayland client.
    pub fn handle_swipe_end(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
        cancelled: bool,
        time: u32,
    ) -> bool {
        if !self
            .pointer_gesture_owner
            .end(device, PointerGestureKind::Swipe)
        {
            return false;
        }
        self.pointing.interaction_engine.end_swipe(device, cancelled);
        self.publish_completed_interactions();
        let Some(pointer) = self.seat.get_pointer() else {
            return true;
        };
        pointer.gesture_swipe_end(
            self,
            &GestureSwipeEndEvent {
                serial: SERIAL_COUNTER.next_serial(),
                time,
                cancelled,
            },
        );
        pointer.frame(self);
        true
    }

    /// Sends a touchpad pinch-begin event to the focused Wayland client.
    pub fn handle_pinch_begin(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
        fingers: u32,
        time: u32,
    ) -> bool {
        if fingers == 0 {
            return false;
        }
        if !self
            .pointer_gesture_owner
            .begin(device, PointerGestureKind::Pinch)
        {
            return false;
        }
        self.pointing.interaction_engine.begin_pinch(device, fingers);
        let Some(pointer) = self.seat.get_pointer() else {
            return true;
        };
        pointer.gesture_pinch_begin(
            self,
            &GesturePinchBeginEvent {
                serial: SERIAL_COUNTER.next_serial(),
                time,
                fingers,
            },
        );
        pointer.frame(self);
        true
    }

    /// Sends a touchpad pinch update to the focused Wayland client.
    pub fn handle_pinch_update(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
        delta_x: f64,
        delta_y: f64,
        scale: f64,
        rotation: f64,
        time: u32,
    ) {
        if !delta_x.is_finite()
            || !delta_y.is_finite()
            || !scale.is_finite()
            || scale <= 0.0
            || !rotation.is_finite()
        {
            return;
        }
        if !self
            .pointer_gesture_owner
            .owns(device, PointerGestureKind::Pinch)
        {
            return;
        }
        self.pointing.interaction_engine
            .update_pinch(device, scale, rotation);
        let Some(pointer) = self.seat.get_pointer() else {
            return;
        };
        pointer.gesture_pinch_update(
            self,
            &GesturePinchUpdateEvent {
                time,
                delta: (delta_x, delta_y).into(),
                scale,
                rotation,
            },
        );
        pointer.frame(self);
    }

    /// Sends a touchpad pinch-end event to the focused Wayland client.
    pub fn handle_pinch_end(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
        cancelled: bool,
        time: u32,
    ) -> bool {
        if !self
            .pointer_gesture_owner
            .end(device, PointerGestureKind::Pinch)
        {
            return false;
        }
        self.pointing.interaction_engine.end_pinch(device, cancelled);
        self.publish_completed_interactions();
        let Some(pointer) = self.seat.get_pointer() else {
            return true;
        };
        pointer.gesture_pinch_end(
            self,
            &GesturePinchEndEvent {
                serial: SERIAL_COUNTER.next_serial(),
                time,
                cancelled,
            },
        );
        pointer.frame(self);
        true
    }

    /// Sends a touchpad hold-begin event to the focused Wayland client.
    pub fn handle_hold_begin(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
        fingers: u32,
        time: u32,
    ) -> bool {
        if fingers == 0 {
            return false;
        }
        if !self
            .pointer_gesture_owner
            .begin(device, PointerGestureKind::Hold)
        {
            return false;
        }
        self.pointing.interaction_engine.begin_hold(device, fingers);
        let Some(pointer) = self.seat.get_pointer() else {
            return true;
        };
        pointer.gesture_hold_begin(
            self,
            &GestureHoldBeginEvent {
                serial: SERIAL_COUNTER.next_serial(),
                time,
                fingers,
            },
        );
        pointer.frame(self);
        true
    }

    /// Sends a touchpad hold-end event to the focused Wayland client.
    pub fn handle_hold_end(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
        cancelled: bool,
        time: u32,
    ) -> bool {
        if !self
            .pointer_gesture_owner
            .end(device, PointerGestureKind::Hold)
        {
            return false;
        }
        self.pointing.interaction_engine.end_hold(device, cancelled);
        self.publish_completed_interactions();
        let Some(pointer) = self.seat.get_pointer() else {
            return true;
        };
        pointer.gesture_hold_end(
            self,
            &GestureHoldEndEvent {
                serial: SERIAL_COUNTER.next_serial(),
                time,
                cancelled,
            },
        );
        pointer.frame(self);
        true
    }
}

#[cfg(test)]
#[path = "../../tests/unit/compositor/pointer_gestures_owner_tests.rs"]
mod owner_tests;
