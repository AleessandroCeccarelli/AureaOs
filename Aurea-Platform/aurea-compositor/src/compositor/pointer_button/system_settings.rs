// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! System Settings toggles and modal pointer ownership.

use super::*;

impl AureaCompositor {
    pub(super) fn handle_system_settings_pointer_button(
        &mut self,
        device: InputDeviceId,
        button: u32,
        state: ButtonState,
        location: smithay::utils::Point<f64, smithay::utils::Logical>,
    ) -> bool {
        // System Settings owns its controls. Snap is global; automatic
        // Tiling applies only to the currently selected virtual workspace.
        if state == ButtonState::Pressed
            && is_desktop_context_button(button)
            && self.desktop_interactions.active_panel()
                == Some(aurea_desktop_api::desktop_interaction::DesktopPanelKind::SystemSettings)
        {
            if button == BTN_LEFT {
                let location = location;
                let control = self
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
                        let panel_width = (size.width as f32 * 0.88).clamp(1.0, 1280.0);
                        let panel_height =
                            (panel_width * 82.0 / 88.0).min((size.height as f32 - 32.0).max(1.0));
                        let left = (size.width as f32 - panel_width) / 2.0;
                        let top = (size.height as f32 - panel_height) / 2.0;
                        let sx = panel_width / 256.0;
                        let sy = panel_height / 160.0;
                        let x = (location.x - origin.x as f64) as f32 - left;
                        let y = (location.y - origin.y as f64) as f32 - top;
                        if (168.0 * sx..230.0 * sx).contains(&x)
                            && (58.0 * sy..82.0 * sy).contains(&y)
                        {
                            Some(0_u8)
                        } else if (168.0 * sx..230.0 * sx).contains(&x)
                            && (88.0 * sy..112.0 * sy).contains(&y)
                        {
                            Some(1_u8)
                        } else {
                            None
                        }
                    });
                if let Some(control) = control {
                    let controller = self.tiling_settings.window_management();
                    let mut preferences = controller.snapshot();
                    if control == 0 {
                        preferences.snap_enabled = !preferences.snap_enabled;
                    } else {
                        let workspace = self.window_manager.active_workspace();
                        preferences.automatic_tiling_enabled[workspace] =
                            !preferences.automatic_tiling_enabled[workspace];
                    }
                    controller.set_snap_enabled(preferences.snap_enabled);
                    for (workspace, enabled) in
                        preferences.automatic_tiling_enabled.into_iter().enumerate()
                    {
                        let _ = controller.set_automatic_tiling_enabled(workspace, enabled);
                    }
                    if let Err(error) = self.window_management_store.set(preferences) {
                        tracing::warn!(%error, "Could not persist window-management preferences");
                    }
                    self.request_all_output_frames();
                }
            }
            self.desktop_panel_consumed_buttons.insert((device, button));
            return true;
        }
        false
    }
}
