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
}
