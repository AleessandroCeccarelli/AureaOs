// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shared semantic actions for the desktop canvas, independent of input source.

use aurea_desktop_api::desktop_interaction::{DesktopInteraction, DesktopPosition};
use smithay::utils::{Logical, Point};

use super::AureaCompositor;

/// A desktop-canvas action after the input provider has resolved ownership.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DesktopCanvasAction {
    /// Select an item and apply the existing double-activation policy.
    PrimaryActivation,
    /// Select the item under the location and open the desktop context menu.
    ContextMenu,
}

impl AureaCompositor {
    /// Routes a primary desktop activation identically for direct-touch and pen.
    ///
    /// The shared Dock Launcher target is resolved first; otherwise the
    /// existing desktop-canvas selection and double-activation policy runs.
    /// The caller must have already established Desktop ownership.
    pub(crate) fn route_desktop_primary_activation(&mut self, location: Point<f64, Logical>) {
        if !self.activate_launcher_at(location) {
            self.route_desktop_canvas_action(location, DesktopCanvasAction::PrimaryActivation);
        }
    }

    /// Executes one desktop semantic action without synthesizing pointer events.
    ///
    /// Mouse and direct-touch providers call this only after their own routing
    /// has established that the desktop canvas owns the interaction.
    pub(crate) fn route_desktop_canvas_action(
        &mut self,
        location: Point<f64, Logical>,
        action: DesktopCanvasAction,
    ) {
        match action {
            DesktopCanvasAction::PrimaryActivation => {
                self.select_desktop_item_at(location, true);
            }
            DesktopCanvasAction::ContextMenu => {
                self.select_desktop_item_at(location, false);
                let position = DesktopPosition {
                    x: location.x.round() as i32,
                    y: location.y.round() as i32,
                };
                if self
                    .desktop_interactions
                    .send(DesktopInteraction::ShowContextMenu { position })
                    .is_err()
                {
                    tracing::debug!("Shell context-menu receiver is no longer available");
                }
                self.request_all_output_frames();
            }
        }
    }

    /// Activates the visible Launcher mark from either pointer or direct touch.
    ///
    /// Hit testing uses the same Dock presentation geometry and animation
    /// offset as rendering. A hidden or transitioning-out Dock is not clickable.
    pub(crate) fn activate_launcher_at(&mut self, location: Point<f64, Logical>) -> bool {
        // Reveal policy belongs to the shared semantic hit-test, not to the
        // mouse-only button path. A first direct-touch or pen tap at the Dock
        // edge must reveal and activate the Launcher in the same gesture.
        self.update_dock_reveal(location);

        let now = std::time::Instant::now();
        let dock_motion = self.dock_presentation.dock_presentation(now);
        if !dock_motion.visible {
            return false;
        }

        let style = self.dock_presentation.style();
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
                let presentation =
                    style.presentation((size.width as f32, size.height as f32), true)?;
                let local_location = (
                    (location.x - origin.x as f64) as f32,
                    (location.y - origin.y as f64) as f32 - dock_motion.offset_y,
                );
                presentation
                    .launcher_mark
                    .contains(local_location)
                    .then_some(())
            })
            .is_some();

        if !hit {
            return false;
        }

        if self
            .desktop_interactions
            .send(DesktopInteraction::ToggleLauncher)
            .is_err()
        {
            tracing::debug!("Shell launcher interaction receiver is no longer available");
        }
        self.request_all_output_frames();
        true
    }
}
