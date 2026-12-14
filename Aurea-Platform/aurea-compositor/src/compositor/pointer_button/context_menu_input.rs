// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Desktop context-menu pointer routing and dismissal.

use super::*;

impl AureaCompositor {
    pub(super) fn handle_context_menu_pointer_button(
        &mut self,
        device: InputDeviceId,
        button: u32,
        state: ButtonState,
        location: smithay::utils::Point<f64, smithay::utils::Logical>,
    ) -> bool {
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

        // Snap Layouts owns its picker clicks. A selected preset applies
        // only the primary zone to the active window; it never enables
        // Automatic Tiling or rearranges the other windows.
        if state == ButtonState::Pressed
            && is_desktop_context_button(button)
            && self.desktop_interactions.active_panel()
                == Some(aurea_desktop_api::desktop_interaction::DesktopPanelKind::SnapLayouts)
        {
            if button == BTN_LEFT
                && self
                    .tiling_settings
                    .window_management()
                    .snapshot()
                    .snap_enabled
        false
    }
}
