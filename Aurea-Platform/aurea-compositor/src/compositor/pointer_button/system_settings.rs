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
            if button == BTN_LEFT
                && self.desktop_interactions.settings_section()
                    == aurea_desktop_api::desktop_interaction::SettingsSection::PrivacySecurity
            {
                let clipboard_control = self
                    .output_manager
                    .registry()
                    .iter()
                    .filter(|output| output.is_enabled())
                    .find_map(|output| {
                        let bounds = self.output_manager.logical_bounds(output.id()).ok().flatten()?;
                        let origin = bounds.origin();
                        let size = bounds.size();
                        let panel_width = (size.width as f32 * 0.88).clamp(1.0, 1280.0);
                        let panel_height =
                            (panel_width * 82.0 / 88.0).min((size.height as f32 - 32.0).max(1.0));
                        let left = (size.width as f32 - panel_width) / 2.0;
                        let top = (size.height as f32 - panel_height) / 2.0;
                        let x = ((location.x - origin.x as f64) as f32 - left) / panel_width * 960.0;
                        let y = ((location.y - origin.y as f64) as f32 - top) / panel_height * 600.0;
                        if !(300.0..940.0).contains(&x) || !(100.0..360.0).contains(&y) {
                            return None;
                        }
                        let snapshot = self.desktop_interactions.clipboard_history();
                        if (840.0..920.0).contains(&x) && (118.0..158.0).contains(&y) {
                            Some(aurea_desktop_api::desktop_interaction::ClipboardHistorySettingsAction::SetEnabled(!snapshot.history_enabled))
                        } else if (780.0..826.0).contains(&x) && (238.0..278.0).contains(&y) {
                            Some(aurea_desktop_api::desktop_interaction::ClipboardHistorySettingsAction::SetMaximumEntries(snapshot.maximum_entries.saturating_sub(25).max(1)))
                        } else if (850.0..900.0).contains(&x) && (238.0..278.0).contains(&y) {
                            Some(aurea_desktop_api::desktop_interaction::ClipboardHistorySettingsAction::SetMaximumEntries(snapshot.maximum_entries.saturating_add(25).min(500)))
                        } else if (780.0..826.0).contains(&x) && (300.0..340.0).contains(&y) {
                            let seconds = match snapshot.retention_seconds {
                                86_400 => 2_592_000,
                                2_592_000 => 604_800,
                                _ => 86_400,
                            };
                            Some(aurea_desktop_api::desktop_interaction::ClipboardHistorySettingsAction::SetRetentionSeconds(seconds))
                        } else if (850.0..900.0).contains(&x) && (300.0..340.0).contains(&y) {
                            let seconds = match snapshot.retention_seconds {
                                86_400 => 604_800,
                                604_800 => 2_592_000,
                                _ => 86_400,
                            };
                            Some(aurea_desktop_api::desktop_interaction::ClipboardHistorySettingsAction::SetRetentionSeconds(seconds))
                        } else {
                            None
                        }
                    });
                if let Some(action) = clipboard_control {
                    let _ = self.desktop_interactions.send(
                        aurea_desktop_api::desktop_interaction::DesktopInteraction::ClipboardHistorySettingsAction(action)
                    );
                    self.request_all_output_frames();
                }
            }
            if button == BTN_LEFT {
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
