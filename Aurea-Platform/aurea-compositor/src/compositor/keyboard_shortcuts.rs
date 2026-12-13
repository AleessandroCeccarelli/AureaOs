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
                    | ShortcutAction::RestoreFocusedSnapGroup
                    | ShortcutAction::DissolveFocusedSnapGroup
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
            ShortcutAction::RestoreFocusedSnapGroup
            | ShortcutAction::DissolveFocusedSnapGroup => {
                let Some(surface) = self.window_manager.active_workspace_surface() else {
                    return false;
                };
                let Some(group_id) = self.window_manager.snap_group_for_surface(&surface) else {
                    return false;
                };
                let changed = match action {
                    ShortcutAction::RestoreFocusedSnapGroup => {
                        self.window_manager.restore_snap_group(group_id)
                    }
                    ShortcutAction::DissolveFocusedSnapGroup => {
                        self.window_manager.dissolve_snap_group(group_id)
                    }
                    _ => unreachable!("matched only Snap group actions"),
                };
                if changed {
                    self.request_all_output_frames();
                }
                changed
            }
            ShortcutAction::ToggleEmojiPicker => self
                .desktop_interactions
                .send(aurea_desktop_api::desktop_interaction::DesktopInteraction::ToggleEmojiPicker)
                .is_ok(),
            ShortcutAction::ToggleLauncher => self
                .desktop_interactions
                .send(aurea_desktop_api::desktop_interaction::DesktopInteraction::ToggleLauncher)
                .is_ok(),

    /// Applies the keyboard-focused Snap Layout to the active window.
    /// The output under the current pointer is the interaction output, matching
    /// the output-local placement behavior used by pointer selection.
    pub(crate) fn apply_snap_layout_selection(&mut self) {
        use aurea_desktop_api::desktop_interaction::DesktopInteraction;

        let selected = self.snap_layout_selected_index.min(
            crate::tiling::snap_layout::SNAP_LAYOUT_CARDS.len().saturating_sub(1),
        );
        let preset = crate::tiling::snap_layout::SNAP_LAYOUT_CARDS[selected].preset;
        let pointer_location = self
            .seat
            .get_pointer()
            .map(|pointer| pointer.current_location());

        let output_area = pointer_location.and_then(|location| {
            self.output_manager.registry().iter()
                .filter(|output| output.is_enabled())
                .find_map(|output| {
                    let bounds = self.output_manager.logical_bounds(output.id()).ok().flatten()?;
                    let origin = bounds.origin();
                    let size = bounds.size();
                    let contains_pointer =
                        location.x >= f64::from(origin.x)
                        && location.y >= f64::from(origin.y)
                        && location.x < f64::from(origin.x.saturating_add(size.width))
                        && location.y < f64::from(origin.y.saturating_add(size.height));
                    if !contains_pointer {
                        return None;
                    }
                    crate::tiling::TileRect::new(origin.x, origin.y, size.width, size.height)
                })
        });

        if self.tiling_settings.window_management().snapshot().snap_enabled
            && let (Some(surface), Some(area)) =
                (self.window_manager.active_workspace_surface(), output_area)
        {
            let workspace = self.window_manager.active_workspace();
            let gap = self.tiling_configs[workspace].gap;
            if let Some(zone) = preset.primary_zone(area, gap) {
                self.window_manager.set_toplevel_floating(&surface, true);
                self.window_manager.set_toplevel_geometry(
                    &surface,
                    (zone.x, zone.y),
                    (zone.width, zone.height),
                );
                self.window_manager.raise_toplevel(&surface);
                self.focus_surface(Some(surface));
            }
        }

        let _ = self.desktop_interactions.send(DesktopInteraction::DismissActivePanel);
        self.request_all_output_frames();
    }
        }
    }
}
