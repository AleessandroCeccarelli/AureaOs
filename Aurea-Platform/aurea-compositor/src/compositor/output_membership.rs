// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! output membership operations for AureaCompositor.

use super::*;

impl AureaCompositor {
    pub fn output_manager(&mut self) -> &mut OutputManager {
        &mut self.output_manager
    }

    /// Updates a surface's Wayland output membership after its geometry changes.
    ///
    /// The caller supplies only enabled outputs whose logical bounds intersect
    /// the surface's committed geometry.
    pub fn update_surface_output_membership(
        &mut self,
        surface: &WlSurface,
        intersecting_outputs: impl IntoIterator<Item = (OutputId, Output)>,
    ) {
        self.surface_output_tracker
            .reconcile(surface, intersecting_outputs);
    }

    /// Sends leave events and forgets a surface that has been unmapped.
    pub fn forget_surface_output_membership(&mut self, surface: &WlSurface) {
        self.surface_output_tracker.remove_surface(surface);
    }

    /// Sends leave events for every surface in an unmapped surface tree.
    pub(crate) fn forget_surface_tree_output_membership(&mut self, root: &WlSurface) {
        for surface in crate::render::surface_tree::collect_surface_tree_surfaces(root) {
            self.surface_output_tracker.remove_surface(&surface);
        }
    }

    /// Sends leave events for an output that has been disabled or removed.
    pub fn forget_output_membership(&mut self, output_id: OutputId) {
        self.pending_frame_callbacks.remove(&output_id);
        self.surface_output_tracker.remove_output(output_id);
        // A guided calibration belongs to its assigned physical display.
        // If that output disappears, discard the provisional session rather
        // than leaving a target active with no valid coordinate space.
        let disconnected_touchscreens = self
            .touchscreen_outputs
            .devices_assigned_to(output_id)
            .collect::<Vec<_>>();
        for device in disconnected_touchscreens {
            // Smithay 0.7 exposes seat-wide wl_touch cancellation only.
            // Close any active contact before removing the output mapping;
            // otherwise a client can retain a contact whose future motion
            // can no longer be transformed into a valid output coordinate.
            self.handle_touch_cancel(device, 0);
            self.touchscreen_calibration_sessions.remove_device(device);
        }
        #[cfg(feature = "drm")]
        let disconnected_tablets = self
            .tablet_outputs
            .devices_assigned_to(output_id)
            .collect::<Vec<_>>();
        #[cfg(feature = "drm")]
        for device in disconnected_tablets {
            self.suspend_tablet_output(device);
        }

        self.touchscreen_outputs.remove_output(output_id);
        self.absolute_pointer_outputs.remove_output(output_id);
        self.tablet_outputs.remove_output(output_id);
    }

    /// Reconciles mapped surfaces against enabled outputs and updates client scale.
    pub(crate) fn reconcile_surface_outputs(&mut self) {
        surface_output_reconciliation::reconcile(self);
    }

    /// Clears gesture and touchscreen routing state for a disconnected device.
    pub fn remove_pointing_device_state(
        &mut self,
        device: aurea_desktop_api::input::InputDeviceId,
    ) {
        let time = smithay::utils::Clock::<smithay::utils::Monotonic>::new()
            .now()
            .as_millis();
        self.handle_touch_cancel(device, time);
        self.release_pointer_buttons_for_device(device, time);
        // Button sequences are owned independently from the physical pressed
        // state. Cancel them even when a mapped/consumed button did not produce
        // a client-facing release during device teardown.
        let cancelled_interactions = self.interaction_coordinator.cancel_device(device);
        if cancelled_interactions > 0 {
            tracing::debug!(
                device_id = device.0,
                cancelled_interactions,
                "Cancelled input interaction sequences for disconnected pointing device"
            );
        }
        self.desktop_panel_consumed_buttons
            .retain(|(owner, _)| *owner != device);
        self.interaction_engine.remove_device(device);
        self.pointer_shake.remove(device);
        self.touchscreen_outputs.remove_device(device);
        self.absolute_pointer_outputs.remove_device(device);
        self.tablet_outputs.remove_device(device);
        self.tablet_calibrations.remove_device(device);
        self.touchscreen_calibrations.remove_device(device);
        self.touchscreen_calibration_sessions.remove_device(device);
        self.touchscreen_slots.remove_device(device);
        self.pointer_manager.remove_device_state(device);
    }

    /// Releases tracker entries for destroyed Wayland surfaces.
    pub fn prune_surface_output_membership(&mut self) {
        self.surface_output_tracker.prune_dead_surfaces();
    }
}
