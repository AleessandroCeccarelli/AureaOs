// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Win+N and pointer handling of the notification center.

use aurea_desktop_api::desktop_interaction::CenterRequest;
use aurea_desktop_api::desktop_interaction::notification_center_layout::{
    CenterHit, hit_test, panel_rect,
};
use super::pointer_location::PointerLocation;

use super::AureaCompositor;

impl AureaCompositor {
    /// Win+N: opens the center, or closes it when already open.
    pub(crate) fn toggle_notification_center(&mut self) -> bool {
        self.desktop_interactions
            .notification_center_controller()
            .toggle();
        self.request_all_output_frames();
        true
    }

    /// Handles a press while the center is open. Returns `true` when the press
    /// landed on the panel and must not reach windows underneath; a press
    /// outside closes the center and passes through.
    pub(crate) fn handle_notification_center_press(
        &mut self,
        location: PointerLocation,
        primary: bool,
    ) -> bool {
        let controller = self.desktop_interactions.notification_center_controller();
        if !controller.is_open() {
            return false;
        }
        let snapshot = controller.snapshot();
        let hit = self
            .output_manager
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
                let panel = panel_rect((size.width as f32, size.height as f32))?;
                hit_test(
                    panel,
                    (
                        (location.x - origin.x as f64) as f32,
                        (location.y - origin.y as f64) as f32,
                    ),
                    snapshot.entries.len(),
                )
            });
        let Some(hit) = hit else {
            controller.set_open(false);
            self.request_all_output_frames();
            return false;
        };
        if primary {
            match hit {
                CenterHit::Close(index) => {
                    if let Some(entry) = snapshot.entries.get(index) {
                        controller.request(CenterRequest::Remove(entry.id.clone()));
                    }
                }
                CenterHit::ClearAll => controller.request(CenterRequest::ClearAll),
                CenterHit::Panel => {}
            }
        }
        self.request_all_output_frames();
        true
    }
}
