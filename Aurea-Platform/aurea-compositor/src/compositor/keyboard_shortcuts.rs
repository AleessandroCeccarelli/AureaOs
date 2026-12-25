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
        use crate::input::shortcuts::{ShortcutAction, resolve_configured_shortcut};

        let Some(action) =
            resolve_configured_shortcut(keysym, modifiers, &self.keyboard_shortcuts.settings)
        else {
            return false;
        };

        match action {
            ShortcutAction::CreateWorkspace => self.create_workspace().is_some(),
            ShortcutAction::RemoveWorkspace => {
                let active = self.windowing.window_manager.active_workspace();
                self.remove_workspace(active).is_some()
            }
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
                let current = self.windowing.window_manager.active_workspace();
                let count = self.windowing.window_manager.workspace_count();
                let next = match action {
                    ShortcutAction::PreviousWorkspace => (current + count - 1) % count,
                    ShortcutAction::NextWorkspace => (current + 1) % count,
                    ShortcutAction::CreateWorkspace
                    | ShortcutAction::RemoveWorkspace
                    | ShortcutAction::ShowOverview
                    | ShortcutAction::DismissPanel
                    | ShortcutAction::MoveActiveWindowToPreviousWorkspace
                    | ShortcutAction::MoveActiveWindowToNextWorkspace
                    | ShortcutAction::ShowSnapLayouts
                    | ShortcutAction::ToggleLauncher
                    | ShortcutAction::ToggleEmojiPicker
                    | ShortcutAction::ShowClipboardHistory
                    | ShortcutAction::ToggleNotificationCenter
                    | ShortcutAction::OpenSystemSettings
                    | ShortcutAction::ToggleQuickSettings
                    | ShortcutAction::OpenSoundSettings
                    | ShortcutAction::OpenAccessibilitySettings
                    | ShortcutAction::OpenDisplaySettings
                    | ShortcutAction::MinimizeAllWindows
                    | ShortcutAction::RestoreMinimizedWindows
                    | ShortcutAction::ToggleShowDesktop
                    | ShortcutAction::MinimizeOtherWindows
                    | ShortcutAction::SnapActiveWindowLeft
                    | ShortcutAction::SnapActiveWindowRight
                    | ShortcutAction::MaximizeActiveWindow
                    | ShortcutAction::MinimizeOrRestoreActiveWindow
                    | ShortcutAction::MoveActiveWindowToPreviousOutput
                    | ShortcutAction::MoveActiveWindowToNextOutput
                    | ShortcutAction::MaximizeActiveWindowVertically
                    | ShortcutAction::RestoreActiveWindowVerticalGeometry
                    | ShortcutAction::SnapActiveWindowTop
                    | ShortcutAction::SnapActiveWindowBottom
                    | ShortcutAction::OpenFides
                    | ShortcutAction::OpenRunDialog => unreachable!(),
                };

                // Use the compositor-level operation so keyboard focus is updated too.
                self.switch_workspace(next)
            }
            ShortcutAction::MoveActiveWindowToPreviousWorkspace
            | ShortcutAction::MoveActiveWindowToNextWorkspace => {
                let current = self.windowing.window_manager.active_workspace();
                let count = self.windowing.window_manager.workspace_count();
                let target = match action {
                    ShortcutAction::MoveActiveWindowToPreviousWorkspace => {
                        (current + count - 1) % count
                    }
                    ShortcutAction::MoveActiveWindowToNextWorkspace => (current + 1) % count,
                    _ => unreachable!("matched only window-transfer actions"),
                };
                let Some(surface) = self.windowing.window_manager.active_workspace_surface() else {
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
                self.focus_surface(self.windowing.window_manager.active_workspace_surface());
                self.refresh_pointer_focus_at_current_location();
                self.request_all_output_frames();
                true
            }
            ShortcutAction::ShowOverview => self
                .desktop_interactions
                .send(aurea_desktop_api::desktop_interaction::DesktopInteraction::ShowOverview)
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
                self.windowing.snap_layout_selected_index = 0;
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
            ShortcutAction::ShowClipboardHistory => self.show_clipboard_history(),
            ShortcutAction::ToggleNotificationCenter => self.toggle_notification_center(),
            ShortcutAction::OpenSystemSettings => self
                .desktop_interactions
                .send(aurea_desktop_api::desktop_interaction::DesktopInteraction::OpenSystemSettings)
                .is_ok(),
            ShortcutAction::ToggleQuickSettings => self
                .desktop_interactions
                .send(aurea_desktop_api::desktop_interaction::DesktopInteraction::ToggleDockQuickSettings)
                .is_ok(),
            ShortcutAction::OpenSoundSettings => self
                .desktop_interactions
                .send(aurea_desktop_api::desktop_interaction::DesktopInteraction::OpenSettingsSection {
                    section: aurea_desktop_api::desktop_interaction::SettingsSection::Sound,
                })
                .is_ok(),
            ShortcutAction::OpenAccessibilitySettings => self
                .desktop_interactions
                .send(aurea_desktop_api::desktop_interaction::DesktopInteraction::OpenSettingsSection {
                    section: aurea_desktop_api::desktop_interaction::SettingsSection::Accessibility,
                })
                .is_ok(),
            ShortcutAction::OpenDisplaySettings => self
                .desktop_interactions
                .send(aurea_desktop_api::desktop_interaction::DesktopInteraction::OpenSettingsSection {
                    section: aurea_desktop_api::desktop_interaction::SettingsSection::DisplayVideo,
                })
                .is_ok(),
            ShortcutAction::MinimizeAllWindows => self.minimize_all_windows(),
            ShortcutAction::RestoreMinimizedWindows => self.restore_active_workspace_minimized_windows(),
            ShortcutAction::ToggleShowDesktop => self.toggle_show_desktop(),
            ShortcutAction::MinimizeOtherWindows => self.minimize_other_windows(),
            ShortcutAction::SnapActiveWindowLeft => self.snap_active_window_to_side(false),
            ShortcutAction::SnapActiveWindowRight => self.snap_active_window_to_side(true),
            ShortcutAction::MaximizeActiveWindow => self.maximize_active_window(),
            ShortcutAction::MinimizeOrRestoreActiveWindow => self.minimize_or_restore_active_window(),
            ShortcutAction::MoveActiveWindowToPreviousOutput => self.move_active_window_to_adjacent_output(false),
            ShortcutAction::MoveActiveWindowToNextOutput => self.move_active_window_to_adjacent_output(true),
            ShortcutAction::MaximizeActiveWindowVertically => self.maximize_active_window_vertically(),
            ShortcutAction::RestoreActiveWindowVerticalGeometry => self.restore_active_window_vertical_geometry(),
            ShortcutAction::SnapActiveWindowTop => self.snap_active_window_vertical_half(false),
            ShortcutAction::SnapActiveWindowBottom => self.snap_active_window_vertical_half(true),
            ShortcutAction::OpenFides => self.desktop_interactions.send(
                aurea_desktop_api::desktop_interaction::DesktopInteraction::OpenFides,
            ).is_ok(),
            ShortcutAction::OpenRunDialog => self.desktop_interactions.send(
                aurea_desktop_api::desktop_interaction::DesktopInteraction::OpenRunDialog,
            ).is_ok(),
            ShortcutAction::ToggleLauncher => self
                .desktop_interactions
                .send(aurea_desktop_api::desktop_interaction::DesktopInteraction::ToggleLauncher)
                .is_ok(),
        }
    }

    /// Applies the keyboard-focused Snap Layout to the active window.
    /// The output under the current pointer is the interaction output, matching
    /// the output-local placement behavior used by pointer selection.
    pub(crate) fn apply_snap_layout_selection(&mut self) {
        use aurea_desktop_api::desktop_interaction::DesktopInteraction;

        let selected = self.windowing.snap_layout_selected_index.min(
            crate::tiling::snap_layout::SNAP_LAYOUT_CARDS
                .len()
                .saturating_sub(1),
        );
        let preset = crate::tiling::snap_layout::SNAP_LAYOUT_CARDS[selected].preset;
        let pointer_location = self
            .seat
            .get_pointer()
            .map(|pointer| pointer.current_location());

        let output_area = pointer_location.and_then(|location| {
            self.display.output_manager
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
                    let origin_x = origin.x as f64;
                    let origin_y = origin.y as f64;
                    let contains_pointer = location.x >= origin_x
                        && location.y >= origin_y
                        && location.x < origin_x + f64::from(size.width)
                        && location.y < origin_y + f64::from(size.height);
                    if !contains_pointer {
                        return None;
                    }
                    crate::tiling::TileRect::new(origin.x, origin.y, size.width, size.height)
                })
        });

        if self
            .tiling_settings
            .window_management()
            .snapshot()
            .snap_enabled
            && let (Some(surface), Some(area)) =
                (self.windowing.window_manager.active_workspace_surface(), output_area)
        {
            let workspace = self.windowing.window_manager.active_workspace();
            let gap = self.windowing.tiling_configs[workspace].gap;
            if let Some(zone) = preset.primary_zone(area, gap) {
                self.windowing.window_manager.set_toplevel_floating(&surface, true);
                if self.windowing.window_manager.set_toplevel_geometry(
                    &surface,
                    (zone.x, zone.y),
                    (zone.width, zone.height),
                ) {
                    self.synchronize_native_window_geometry(&surface);
                }
                self.windowing.window_manager.raise_toplevel(&surface);
                self.focus_surface(Some(surface));
            }
        }

        let _ = self
            .desktop_interactions
            .send(DesktopInteraction::DismissActivePanel);
        self.request_all_output_frames();
    }
}
