// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pointer handling for system notification toasts.
//!
//! The compositor only reports hover and clicks to the shared controller; the
//! Shell, which owns the notification service, applies the resulting requests.

use aurea_desktop_api::desktop_interaction::notification_toast_layout::{
    ToastHit, hit_test, stack_layout,
};
use aurea_desktop_api::desktop_interaction::{ToastHover, ToastRequest};
use super::pointer_location::PointerLocation;

use super::AureaCompositor;

impl AureaCompositor {
    /// Wakes the render loop when a toast or OSD changed, and reports whether
    /// the OSD is still animating (one extra frame is drawn after it ends so
    /// the plate is cleared).
    pub fn notification_presentation_active(&mut self) -> bool {
        let toasts = self
            .desktop_interactions
            .notification_toast_controller()
            .revision();
        let osd = self.desktop_interactions.osd_controller();
        let osd_revision = osd.revision();
        // The Settings page projection shares the second slot: any change wakes
        // the loop so the open panel redraws.
        let settings = self
            .desktop_interactions
            .notification_settings_controller()
            .revision();
        let tiles = self
            .desktop_interactions
            .quick_tiles_controller()
            .revision();
        let sliders = self
            .desktop_interactions
            .quick_sliders_controller()
            .revision();
        let center = self
            .desktop_interactions
            .notification_center_controller()
            .revision();
        let osd_revision = osd_revision
            ^ settings.rotate_left(32)
            ^ tiles.rotate_left(16)
            ^ center.rotate_left(48)
            ^ sliders.rotate_left(24);
        let osd_active = osd.is_active_at(std::time::Instant::now());
        let changed = self.notification_seen != (toasts, osd_revision);
        let ended = self.notification_osd_was_active && !osd_active;
        self.notification_seen = (toasts, osd_revision);
        self.notification_osd_was_active = osd_active;
        if changed || ended {
            self.request_all_output_frames();
        }
        osd_active
            || self
                .desktop_interactions
                .notification_toast_controller()
                .is_animating()
    }

    /// Finds the toast control under `location`, on whichever output holds it.
    fn notification_toast_hit(&self, location: PointerLocation) -> Option<ToastHit> {
        let snapshot = self
            .desktop_interactions
            .notification_toast_controller()
            .snapshot();
        if snapshot.entries.is_empty() {
            return None;
        }
        let counts: Vec<usize> = snapshot.entries.iter().map(|e| e.actions.len()).collect();
        self.display.output_manager
            .registry()
            .iter()
            .filter(|output| output.is_enabled())
            .find_map(|output| {
                let bounds = self
                    .output_manager
                    .logical_bounds(output.id())
                    .ok()
                    .flatten()?;
                let origin = bounds.origin();
                let size = bounds.size();
                let layout = stack_layout((size.width as f32, size.height as f32), &counts);
                hit_test(
                    &layout,
                    (
                        (location.x - origin.x as f64) as f32,
                        (location.y - origin.y as f64) as f32,
                    ),
                )
            })
    }

    /// Follows the pointer over the stack so close/action/clear-all light up.
    pub(crate) fn update_notification_toast_hover(&mut self, location: PointerLocation) {
        let controller = self.desktop_interactions.notification_toast_controller();
        if controller.is_empty() {
            return;
        }
        let hover = match self.notification_toast_hit(location) {
            Some(ToastHit::Close(index)) => Some(ToastHover::Close(index)),
            Some(ToastHit::Action(index, slot)) => Some(ToastHover::Action(index, slot)),
            Some(ToastHit::ClearAll) => Some(ToastHover::ClearAll),
            Some(ToastHit::Card(index)) => Some(ToastHover::Card(index)),
            None => None,
        };
        if controller.set_hover(hover) {
            self.request_all_output_frames();
        }
    }

    /// Handles a button press over a toast. Returns `true` when the press
    /// landed on the stack and must not reach windows underneath.
    pub(crate) fn handle_notification_toast_press(
        &mut self,
        location: PointerLocation,
        primary: bool,
    ) -> bool {
        let Some(hit) = self.notification_toast_hit(location) else {
            return false;
        };
        if !primary {
            return true;
        }
        let controller = self.desktop_interactions.notification_toast_controller();
        let snapshot = controller.snapshot();
        match hit {
            ToastHit::Close(index) => {
                if let Some(entry) = snapshot.entries.get(index) {
                    controller.request(ToastRequest::Dismiss(entry.id.clone()));
                }
            }
            ToastHit::Action(index, slot) => {
                if let Some((entry, action)) = snapshot
                    .entries
                    .get(index)
                    .and_then(|entry| entry.actions.get(slot).map(|action| (entry, action)))
                {
                    controller.request(ToastRequest::Invoke {
                        id: entry.id.clone(),
                        action_id: action.id().to_owned(),
                    });
                }
            }
            ToastHit::ClearAll => controller.request(ToastRequest::DismissAll),
            ToastHit::Card(_) => {}
        }
        self.request_all_output_frames();
        true
    }
}
