// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Execution coordinator for resolved desktop keyboard shortcuts.

use smithay::input::keyboard::{Keysym, ModifiersState};

use super::AureaCompositor;

impl AureaCompositor {
    /// Applies a resolved global keyboard shortcut to the desktop state.
    ///
    /// Returns `true` when the shortcut was recognized and applied. The input
    /// backend is responsible for calling this only for key press events.
    pub fn handle_keyboard_shortcut(&mut self, keysym: Keysym, modifiers: ModifiersState) -> bool {
        use crate::input::shortcuts::{ShortcutAction, resolve_shortcut};

        let Some(action) = resolve_shortcut(keysym, modifiers) else {
            return false;
        };

        match action {
            ShortcutAction::DismissPanel => {
                // Escape belongs to the focused client unless compositor-owned
                // desktop chrome is currently visible.
                if self.desktop_interactions.active_panel().is_none() {
                    return false;
                }
                self.desktop_interactions
                    .send(aurea_desktop_api::desktop_interaction::DesktopInteraction::DismissActivePanel)
                    .is_ok()
            }
            ShortcutAction::PreviousWorkspace | ShortcutAction::NextWorkspace => {
                let current = self.window_manager.active_workspace();
                let count = crate::window_manager::WindowManager::WORKSPACE_COUNT;
                let next = match action {
                    ShortcutAction::PreviousWorkspace => (current + count - 1) % count,
                    ShortcutAction::NextWorkspace => (current + 1) % count,
                    ShortcutAction::ShowOverview
                    | ShortcutAction::ShowAppExpose
                    | ShortcutAction::DismissPanel
                    | ShortcutAction::MoveActiveWindowToPreviousWorkspace
                    | ShortcutAction::MoveActiveWindowToNextWorkspace
                    | ShortcutAction::IncreaseTilingMasterRatio
                    | ShortcutAction::DecreaseTilingMasterRatio
                    | ShortcutAction::ToggleTilingSplitAxis
                    | ShortcutAction::ResetTilingMasterRatio
                    | ShortcutAction::ShowSnapLayouts
                    | ShortcutAction::ToggleLauncher
                    | ShortcutAction::ToggleEmojiPicker => unreachable!(),
                };

                // Use the compositor-level operation so keyboard focus is updated too.
                self.switch_workspace(next)
            }
            ShortcutAction::MoveActiveWindowToPreviousWorkspace
            | ShortcutAction::MoveActiveWindowToNextWorkspace => {
                let current = self.window_manager.active_workspace();
                let count = crate::window_manager::WindowManager::WORKSPACE_COUNT;
                let target = match action {
                    ShortcutAction::MoveActiveWindowToPreviousWorkspace => {
                        (current + count - 1) % count
                    }
                    ShortcutAction::MoveActiveWindowToNextWorkspace => (current + 1) % count,
                    _ => unreachable!("matched only window-transfer actions"),
                };
                let Some(surface) = self.window_manager.active_workspace_surface() else {
                    return false;
                };
                if !self
                    .window_manager
                    .move_toplevel_to_workspace(&surface, target)
                {
                    return false;
                }

                // Keep the current desktop active and focus the next visible
                // window after the moved surface leaves this workspace.
                super::tiling::retile_active_workspace(self);
                self.focus_surface(self.window_manager.active_workspace_surface());
                self.refresh_pointer_focus_at_current_location();
                self.request_all_output_frames();
                true
            }
            ShortcutAction::IncreaseTilingMasterRatio
            | ShortcutAction::DecreaseTilingMasterRatio
            | ShortcutAction::ResetTilingMasterRatio => {
                let workspace = self.window_manager.active_workspace();
                let Some(config) = self.workspace_tiling_config(workspace) else {
                    return false;
                };
                let ratio = match action {
                    ShortcutAction::IncreaseTilingMasterRatio => {
                        config.master_ratio.per_mille().saturating_add(50).min(900)
                    }
                    ShortcutAction::DecreaseTilingMasterRatio => {
                        config.master_ratio.per_mille().saturating_sub(50).max(100)
                    }
                    ShortcutAction::ResetTilingMasterRatio => 500,
                    _ => unreachable!("matched only master-ratio actions"),
                };
                self.set_workspace_tiling_ratio(workspace, ratio)
            }
            ShortcutAction::ToggleTilingSplitAxis => {
                let workspace = self.window_manager.active_workspace();
                let Some(config) = self.workspace_tiling_config(workspace) else {
                    return false;
                };
                let axis = match config.axis {
                    crate::tiling::SplitAxis::Horizontal => crate::tiling::SplitAxis::Vertical,
                    crate::tiling::SplitAxis::Vertical => crate::tiling::SplitAxis::Horizontal,
                };
                self.set_workspace_tiling_axis(workspace, axis)
            }
            ShortcutAction::ShowOverview => self
                .desktop_interactions
                .send(aurea_desktop_api::desktop_interaction::DesktopInteraction::ShowOverview)
                .is_ok(),
            ShortcutAction::ShowAppExpose => self
                .desktop_interactions
                .send(aurea_desktop_api::desktop_interaction::DesktopInteraction::ShowAppExpose)
                .is_ok(),
            ShortcutAction::ShowSnapLayouts => {
                if !self
                    .tiling_settings
                    .window_management()
                    .snapshot()
                    .snap_enabled
                {
                    return false;
                }
                self.snap_layout_selected_index = 0;
                self.desktop_interactions
                    .send(
                        aurea_desktop_api::desktop_interaction::DesktopInteraction::ShowSnapLayouts,
                    )
                    .is_ok()
            }
            ShortcutAction::ToggleEmojiPicker => self
                .desktop_interactions
                .send(aurea_desktop_api::desktop_interaction::DesktopInteraction::ToggleEmojiPicker)
                .is_ok(),
            ShortcutAction::ToggleLauncher => self
                .desktop_interactions
                .send(aurea_desktop_api::desktop_interaction::DesktopInteraction::ToggleLauncher)
                .is_ok(),
        }
    }
}
