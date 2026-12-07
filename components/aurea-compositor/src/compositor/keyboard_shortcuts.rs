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
                    | ShortcutAction::ToggleLauncher => unreachable!(),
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
                if !self.window_manager.move_toplevel_to_workspace(&surface, target) {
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
            ShortcutAction::ShowOverview => self
                .desktop_interactions
                .send(aurea_desktop_api::desktop_interaction::DesktopInteraction::ShowOverview)
                .is_ok(),
            ShortcutAction::ShowAppExpose => self
                .desktop_interactions
                .send(aurea_desktop_api::desktop_interaction::DesktopInteraction::ShowAppExpose)
                .is_ok(),
            ShortcutAction::ToggleLauncher => self
                .desktop_interactions
                .send(aurea_desktop_api::desktop_interaction::DesktopInteraction::ToggleLauncher)
                .is_ok(),
        }
    }
}
