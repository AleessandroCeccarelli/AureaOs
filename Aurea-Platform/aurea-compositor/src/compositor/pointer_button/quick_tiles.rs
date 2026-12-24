// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pointer handling of the Quick Settings toggle tiles. The panel rectangle
//! and the tile rectangles come from
//! `aurea_desktop_api::desktop_interaction::quick_tiles_layout`, the same
//! functions the artwork uses.

use aurea_desktop_api::desktop_interaction::DesktopPanelKind;
use aurea_desktop_api::desktop_interaction::quick_tiles_layout::{
    panel_point, panel_rect, tile_at,
};

use super::*;

impl AureaCompositor {
    /// Toggles the tile under the pointer. Returns `true` when the press landed
    /// on a tile (available or not), so it never reaches windows underneath.
    pub(super) fn handle_quick_tiles_press(
        &mut self,
        location: crate::compositor::pointer_location::PointerLocation,
    ) -> bool {
        if self.desktop_interactions.active_panel() != Some(DesktopPanelKind::DockQuickSettings) {
            return false;
        }
        let style = self.dock_presentation.style();
        let tile = self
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
                let size = (bounds.size().width as f32, bounds.size().height as f32);
                let dock_surface = style.presentation(size, true).map(|dock| dock.surface);
                let panel = panel_rect(size, dock_surface);
                let point = (
                    (location.x - origin.x as f64) as f32,
                    (location.y - origin.y as f64) as f32,
                );
                tile_at(panel_point(panel, point)?)
            });
        let Some(tile) = tile else {
            return false;
        };
        self.desktop_interactions
            .quick_tiles_controller()
            .toggle(tile);
        self.request_all_output_frames();
        true
    }
}
