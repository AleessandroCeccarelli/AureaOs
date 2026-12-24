// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pointer handling of the clipboard-history row in Privacy settings.

use aurea_desktop_api::desktop_interaction::clipboard_history_layout::settings_row_rect;
use aurea_desktop_api::desktop_interaction::{
    ClipboardHistoryPanelRequest, DesktopPanelKind, SettingsSection,
};

use super::*;

impl AureaCompositor {
    /// Toggles clipboard history when the Privacy settings row is clicked.
    pub(super) fn handle_clipboard_setting_press(
        &mut self,
        location: crate::compositor::pointer_location::PointerLocation,
    ) -> bool {
        if self.desktop_interactions.active_panel() != Some(DesktopPanelKind::SystemSettings)
            || self.desktop_interactions.settings_section() != SettingsSection::PrivacySecurity
        {
            return false;
        }
        let row = settings_row_rect();
        let hit = self
            .output_manager
            .registry()
            .iter()
            .filter(|output| output.is_enabled())
            .any(|output| {
                let Some(bounds) = self
                    .output_manager
                    .logical_bounds(output.id())
                    .ok()
                    .flatten()
                else {
                    return false;
                };
                let origin = bounds.origin();
                let size = bounds.size();
                // Same panel geometry as the other System Settings hit maps.
                let panel_width = (size.width as f32 * 0.88).clamp(1.0, 1280.0);
                let panel_height =
                    (panel_width * 82.0 / 88.0).min((size.height as f32 - 32.0).max(1.0));
                let left = (size.width as f32 - panel_width) / 2.0;
                let top = (size.height as f32 - panel_height) / 2.0;
                let x = ((location.x - origin.x as f64) as f32 - left) / (panel_width / 960.0);
                let y = ((location.y - origin.y as f64) as f32 - top) / (panel_height / 600.0);
                row.contains((x, y))
            });
        if !hit {
            return false;
        }
        let panel = self
            .desktop_interactions
            .clipboard_history_panel_controller();
        panel.request(if panel.snapshot().enabled {
            ClipboardHistoryPanelRequest::Disable
        } else {
            ClipboardHistoryPanelRequest::Enable
        });
        self.request_all_output_frames();
        true
    }
}
