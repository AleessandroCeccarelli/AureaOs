// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Route absolute touchscreen contacts to their mapped Wayland output.

use smithay::{
    input::touch::{DownEvent, MotionEvent, UpEvent},
    utils::{Point, SERIAL_COUNTER},
};

use super::AureaCompositor;
use crate::{
    input::{
        coordinator::{InputSource, InteractionKey, InteractionOwner},
        pointing::touchscreen_transform::transform_touch_coordinates,
    },
    output::OutputId,
};

impl AureaCompositor {
    /// Desktop-canvas gestures must not consume contacts while a compositor
    /// panel owns the visible interaction layer. Application surfaces are
    /// already excluded by the native touch focus hit test.
    fn touchscreen_desktop_canvas_available(&self) -> bool {
        self.desktop_interactions.active_panel().is_none()
            && self.snap_assist.is_none()
            && !self.desktop_interactions.context_menu_is_open()
    }

    /// Converts normalized device coordinates into global logical coordinates.
    ///
    /// A touchscreen is automatically mapped only on a single-output desktop.
    /// Multi-monitor desktops require an explicit physical device assignment.
    fn touchscreen_location(
        &self,
        device: aurea_desktop_api::input::InputDeviceId,
        x: f64,
        y: f64,
    ) -> Option<Point<f64, smithay::utils::Logical>> {
        if !x.is_finite() || !y.is_finite() {
            return None;
        }

        let output: OutputId = self.touchscreen_output(device)?;
        let bounds = self.output_manager.logical_bounds(output).ok()??;
        let origin = bounds.origin();
        let size = bounds.size();
        let transform = self.output_manager.registry().get(output)?.transform();

        if size.width == 0 || size.height == 0 {
            return None;
        }

        let swaps_dimensions = matches!(
            transform,
            smithay::utils::Transform::_90
                | smithay::utils::Transform::_270
                | smithay::utils::Transform::Flipped90
                | smithay::utils::Transform::Flipped270
        );
        let (source_width, source_height) = if swaps_dimensions {
            (size.height, size.width)
        } else {
            (size.width, size.height)
        };
        // libinput supplies coordinates in the source output's pixel extent.
        // Calibration operates in normalized device space before output rotation.
        let source_max_x = f64::from(source_width.saturating_sub(1).max(1));
        let source_max_y = f64::from(source_height.saturating_sub(1).max(1));
        let (normalized_x, normalized_y) = self
            .touchscreen_calibrations
            .get(device)
            .apply(x / source_max_x, y / source_max_y)?;
        let calibrated_x = normalized_x * source_max_x;
        let calibrated_y = normalized_y * source_max_y;

        let (transformed_x, transformed_y) = transform_touch_coordinates(
            transform,
            calibrated_x,
            calibrated_y,
            f64::from(source_width),
            f64::from(source_height),
        )?;
        let local_x = transformed_x.clamp(0.0, f64::from(size.width - 1));
        let local_y = transformed_y.clamp(0.0, f64::from(size.height - 1));

        Some(Point::from((
            origin.x as f64 + local_x,
            origin.y as f64 + local_y,
        )))
    }

    fn touchscreen_focus(
        &self,
        location: Point<f64, smithay::utils::Logical>,
    ) -> Option<(
        wayland_server::protocol::wl_surface::WlSurface,
        Point<f64, smithay::utils::Logical>,
    )> {
        let scene = crate::render::RenderScene::from_window_manager(&self.window_manager);
        scene.surface_under(location).map(|(surface, origin, _)| {
            (
                surface,
                Point::from((f64::from(origin.x), f64::from(origin.y))),
            )
        })
    }

    /// Returns the logical pixel extent used to transform a device's absolute coordinates.
    pub fn touchscreen_extent(
        &self,
        device: aurea_desktop_api::input::InputDeviceId,
    ) -> Option<(i32, i32)> {
        let output = self.touchscreen_output(device)?;
        let bounds = self.output_manager.logical_bounds(output).ok()??;
        let size = bounds.size();
        let transform = self.output_manager.registry().get(output)?.transform();
        let swaps_dimensions = matches!(
            transform,
            smithay::utils::Transform::_90
                | smithay::utils::Transform::_270
                | smithay::utils::Transform::Flipped90
                | smithay::utils::Transform::Flipped270
        );
        let (source_width, source_height) = if swaps_dimensions {
            (size.height, size.width)
        } else {
            (size.width, size.height)
        };
        let width = i32::try_from(source_width).ok()?;
        let height = i32::try_from(source_height).ok()?;

        (width > 0 && height > 0).then_some((width, height))
    }

    /// Starts a contact from one physical touchscreen.
    pub fn handle_touch_down(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
        physical_slot: u32,
        x: f64,
        y: f64,
        time: u32,
    ) {
        // Guided calibration owns the complete touch stream. Capture raw,
        // uncalibrated device coordinates before output transforms or the
        // currently active affine profile can affect the measurement.
        if self.touchscreen_calibration_sessions.is_active(device) {
            let Some((width, height)) = self.touchscreen_extent(device) else {
                return;
            };
            let max_x = f64::from(width.saturating_sub(1).max(1));
            let max_y = f64::from(height.saturating_sub(1).max(1));
            if let Err(error) = self.touchscreen_calibration_sessions.begin_contact(
                device,
                physical_slot,
                (x / max_x).clamp(0.0, 1.0),
                (y / max_y).clamp(0.0, 1.0),
            ) {
                tracing::warn!(
                    device_id = device.0,
                    ?error,
                    "Unable to claim touchscreen calibration contact"
                );
            }
            self.request_all_output_frames();
            return;
        }
        let Some(location) = self.touchscreen_location(device, x, y) else {
            return;
        };
        // A physical slot represents one active contact. A duplicate Down
        // must not reuse its seat slot: forwarding a second wl_touch.down for
        // the same slot would corrupt the client's contact lifecycle.
        if self.touchscreen_slots.get(device, physical_slot).is_some() {
            tracing::warn!(
                device = device.0,
                ?physical_slot,
                "Ignoring duplicate touchscreen down for an active slot"
            );
            return;
        }
        let Some(slot) = self.touchscreen_slots.acquire(device, physical_slot) else {
            return;
        };
        let Some(touch) = self.touch.clone() else {
            self.touchscreen_slots.release(device, physical_slot);
            return;
        };

        // Determine the target once: both ownership and the initial native
        // wl_touch focus are fixed from the same hit-test result.
        let focus = self.touchscreen_focus(location);
        let Some(sequence) = self.touchscreen_slots.sequence(device, physical_slot) else {
            self.touchscreen_slots.release(device, physical_slot);
            tracing::warn!(
                device = device.0,
                "Allocated touchscreen slot has no interaction sequence"
            );
            return;
        };
        let owner = if focus.is_some() {
            InteractionOwner::Application
        } else {
            InteractionOwner::Desktop
        };
        let key = InteractionKey { device, sequence };
        if let Err(error) = self
            .interaction_coordinator
            .begin(key, InputSource::Touchscreen, owner)
        {
            self.touchscreen_slots.release(device, physical_slot);
            tracing::warn!(
                ?error,
                device = device.0,
                sequence,
                "Could not claim touchscreen contact; rejecting down event"
            );
            return;
        }
        if !self
            .touch_contact_tracker
            .begin(key, (location.x, location.y), time)
        {
            // Keep coordinator, slot map and recognizer state transactional:
            // reject the native down if any layer cannot claim the contact.
            let _ = self
                .interaction_coordinator
                .finish(key, InputSource::Touchscreen);
            self.touchscreen_slots.release(device, physical_slot);
            tracing::warn!(
                device = device.0,
                sequence,
                "Could not start touchscreen contact tracking; rejecting down event"
            );
            return;
        }

        touch.down(
            self,
            focus,
            &DownEvent {
                slot: smithay::backend::input::TouchSlot::from(Some(slot)),
                location,
                serial: SERIAL_COUNTER.next_serial(),
                time,
            },
        );
        self.request_all_output_frames();
    }

    /// Updates an active contact without changing its original surface focus.
    pub fn handle_touch_motion(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
        physical_slot: u32,
        x: f64,
        y: f64,
        time: u32,
    ) {
        // Calibration captures a single raw point on Down; all subsequent
        // movement is deliberately withheld from Wayland clients.
        if self.touchscreen_calibration_sessions.is_active(device) {
            return;
        }
        // A malformed motion sample must not leave the contact at an
        // unbounded coordinate or poison gesture tracking. Keep the last
        // valid contact position until a valid sample or release arrives.
        let Some(location) = self.touchscreen_location(device, x, y) else {
            return;
        };
        let Some(slot) = self.touchscreen_slots.get(device, physical_slot) else {
            return;
        };
        let Some(touch) = self.touch.clone() else {
            return;
        };

        if let Some(sequence) = self.touchscreen_slots.sequence(device, physical_slot) {
            let key = InteractionKey { device, sequence };
            if let Ok(owner) = self
                .interaction_coordinator
                .update(key, InputSource::Touchscreen)
            {
                if let Some(update) =
                    self.touch_contact_tracker
                        .update(key, (location.x, location.y), time)
                {
                    tracing::trace!(
                        device = device.0,
                        sequence,
                        ?owner,
                        ?update,
                        "Touchscreen interaction updated"
                    );
                }
            } else {
                tracing::debug!(
                    device = device.0,
                    sequence,
                    "Touchscreen motion has no active interaction owner"
                );
            }
        }

        touch.motion(
            self,
            self.touchscreen_focus(location),
            &MotionEvent {
                slot: smithay::backend::input::TouchSlot::from(Some(slot)),
                location,
                time,
            },
        );
        self.request_all_output_frames();
    }

    /// Ends one contact and releases its seat-wide slot identifier.
    pub fn handle_touch_up(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
        physical_slot: u32,
        time: u32,
    ) {
        if self.touchscreen_calibration_sessions.is_active(device) {
            if let Some((measured_x, measured_y)) = self
                .touchscreen_calibration_sessions
                .end_contact(device, physical_slot)
                && let Err(error) =
                    self.record_touchscreen_calibration_sample(device, measured_x, measured_y)
            {
                tracing::warn!(
                    device_id = device.0,
                    ?error,
                    "Touchscreen calibration sample rejected on release"
                );
            }
            self.request_all_output_frames();
            return;
        }
        let sequence = self.touchscreen_slots.sequence(device, physical_slot);
        let Some(slot) = self.touchscreen_slots.release(device, physical_slot) else {
            return;
        };
        if let Some(sequence) = sequence {
            let key = InteractionKey { device, sequence };
            let origin = self.touch_contact_tracker.origin(key);
            let disposition = self.touch_contact_tracker.finish(key, time);
            let owner = self
                .interaction_coordinator
                .finish(key, InputSource::Touchscreen)
                .ok();
            if let Some(disposition) = disposition {
                tracing::trace!(
                    device = device.0,
                    sequence,
                    ?disposition,
                    ?owner,
                    "Touchscreen contact classified"
                );
                if owner == Some(InteractionOwner::Desktop)
                    && disposition == crate::input::pointing::TouchContactEnd::Tap
                    && self.touchscreen_desktop_canvas_available()
                    && let Some((x, y)) = origin
                {
                    let location = Point::from((x, y));
                    self.route_desktop_primary_activation(location);
                }
            }
        }
        let Some(touch) = self.touch.clone() else {
            return;
        };

        touch.up(
            self,
            &UpEvent {
                slot: smithay::backend::input::TouchSlot::from(Some(slot)),
                serial: SERIAL_COUNTER.next_serial(),
                time,
            },
        );
        self.request_all_output_frames();
    }

    /// Cancels the aggregated Wayland touch sequence when an active device
    /// reports cancellation.
    ///
    /// Smithay 0.7 exposes seat-wide cancellation only. If this device has no
    /// active contact, ignore the late cancel; otherwise cancel the whole seat
    /// and clear every device's slot and interaction state together.
    pub fn handle_touch_cancel(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
        _time: u32,
    ) {
        if self.touchscreen_calibration_sessions.is_active(device) {
            // A cancelled gesture is discarded: it must never count as a
            // calibration point. The next physical contact retries this target.
            self.touchscreen_calibration_sessions
                .cancel_active_contact(device);
            self.request_all_output_frames();
            return;
        }
        // Smithay 0.7 exposes only seat-wide wl_touch.cancel. A device-local
        // cancellation must therefore retire only this device's contacts as
        // individual releases; cancelling the whole seat would interrupt
        // independent contacts coming from other touchscreens.
        let cancelled_device_slots = self.touchscreen_slots.remove_device(device);
        if cancelled_device_slots.is_empty() {
            return;
        }

        self.interaction_coordinator.cancel_device(device);
        self.touch_contact_tracker.cancel_device(device);

        if let Some(touch) = self.touch.clone() {
            for slot in cancelled_device_slots {
                touch.up(
                    self,
                    &UpEvent {
                        slot: smithay::backend::input::TouchSlot::from(Some(slot)),
                        serial: SERIAL_COUNTER.next_serial(),
                        time: _time,
                    },
                );
            }
            self.request_all_output_frames();
        }
    }

    /// Polls stationary contacts so long-press recognition does not depend on
    /// receiving another motion event from the hardware.
    pub fn poll_touchscreen_long_presses(&mut self, now: std::time::Instant) {
        let expired = self.touch_contact_tracker.poll_long_presses(now);
        for key in expired {
            let owner = self
                .interaction_coordinator
                .update(key, InputSource::Touchscreen)
                .ok();
            let origin = self.touch_contact_tracker.origin(key);
            if owner == Some(InteractionOwner::Desktop)
                && self.touchscreen_desktop_canvas_available()
                && let Some((x, y)) = origin
            {
                self.route_desktop_canvas_action(
                    Point::from((x, y)),
                    super::desktop_activation::DesktopCanvasAction::ContextMenu,
                );
            }
            tracing::debug!(
                device = key.device.0,
                sequence = key.sequence,
                ?owner,
                "Touchscreen long-press threshold reached"
            );
        }
    }

    /// Delivers the end of a libinput touch frame to Wayland clients.
    pub fn handle_touch_frame(&mut self) {
        if let Some(touch) = self.touch.clone() {
            touch.frame(self);
            self.request_all_output_frames();
        }
    }
}
