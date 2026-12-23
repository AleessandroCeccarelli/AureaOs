// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Virtual workspace operations and workspace-related window management.

use wayland_server::protocol::wl_surface::WlSurface;

use aurea_desktop_api::desktop_interaction::DesktopInteraction;

use super::AureaCompositor;

impl AureaCompositor {
    /// Toggles Show Desktop while retaining an exact restore set.
    pub fn toggle_show_desktop(&mut self) -> bool {
        if !self.window_manager.toggle_show_desktop() {
            return false;
        }
        super::tiling::retile_active_workspace(self);
        self.reconcile_snap_assist_candidates();
        self.focus_surface(self.window_manager.active_workspace_surface());
        self.refresh_pointer_focus_at_current_location();
        self.request_all_output_frames();
        true
    }

    /// Cycles keyboard focus through visible applications on the active workspace.
    pub fn switch_application(&mut self, forward: bool) -> bool {
        let current = self
            .seat
            .get_keyboard()
            .and_then(|keyboard| keyboard.current_focus());
        let Some(surface) = self
            .window_manager
            .adjacent_toplevel_surface(current.as_ref(), forward)
        else {
            return false;
        };
        if !self.window_manager.raise_toplevel(&surface) {
            return false;
        }
        self.focus_surface(Some(surface));
        self.refresh_pointer_focus_at_current_location();
        self.request_all_output_frames();
        true
    }

    /// Minimizes a window into the Dock's running-app state without closing it.
    pub fn minimize_window(&mut self, surface: &WlSurface) -> bool {
        if !self.window_manager.minimize_toplevel(surface) {
            return false;
        }
        super::tiling::retile_active_workspace(self);
        self.reconcile_snap_assist_candidates();
        self.focus_surface(self.window_manager.active_workspace_surface());
        self.refresh_pointer_focus_at_current_location();
        self.request_all_output_frames();
        true
    }

    /// Minimizes every currently visible application on the active workspace.
    /// The window manager retains each surface so the Dock can restore it later.
    pub fn minimize_all_windows(&mut self) -> bool {
        let surfaces: Vec<WlSurface> = self
            .window_manager
            .mapped_toplevels()
            .map(|surface| surface.wl_surface().clone())
            .collect();
        let mut changed = false;
        for surface in surfaces {
            changed |= self.minimize_window(&surface);
        }
        changed
    }

    /// Snaps the focused window to one half of the output containing its origin.
    pub fn snap_active_window_to_side(&mut self, right: bool) -> bool {
        let Some(surface) = self.seat.get_keyboard().and_then(|keyboard| keyboard.current_focus()) else {
            return false;
        };
        let Some(((x, y), _)) = self.window_manager.mapped_toplevel_drag_geometry(&surface) else {
            return false;
        };
        let area = self.output_manager.registry().iter()
            .filter(|output| output.is_enabled())
            .find_map(|output| {
                let bounds = self.output_manager.logical_bounds(output.id()).ok().flatten()?;
                let origin = bounds.origin();
                let size = bounds.size();
                let contains = i64::from(x) >= origin.x && i64::from(y) >= origin.y
                    && i64::from(x) < origin.x.saturating_add(i64::from(size.width))
                    && i64::from(y) < origin.y.saturating_add(i64::from(size.height));
                contains.then(|| crate::tiling::TileRect::new(origin.x, origin.y, size.width, size.height)).flatten()
            });
        let Some(area) = area else { return false; };
        let half_width = area.width / 2;
        if half_width < crate::window_manager::WindowManager::MIN_WINDOW_WIDTH {
            return false;
        }
        let target_x = if right { area.x.saturating_add(half_width) } else { area.x };
        let target_width = if right { area.width - half_width } else { half_width };
        if !self.window_manager.set_toplevel_floating(&surface, true)
            || !self.window_manager.set_toplevel_geometry(&surface, (target_x, area.y), (target_width, area.height))
        {
            return false;
        }
        self.window_manager.raise_toplevel(&surface);
        self.focus_surface(Some(surface));
        self.refresh_pointer_focus_at_current_location();
        self.request_all_output_frames();
        true
    }

    /// Maximizes the focused window without toggling an already maximized one.
    pub fn maximize_active_window(&mut self) -> bool {
        let Some(surface) = self.seat.get_keyboard().and_then(|keyboard| keyboard.current_focus()) else {
            return false;
        };
        if self.window_manager.is_toplevel_maximized(&surface) {
            return true;
        }
        self.toggle_window_maximized(&surface)
    }

    /// Implements Win+Down: restore a maximized window, otherwise minimize it.
    pub fn minimize_or_restore_active_window(&mut self) -> bool {
        let Some(surface) = self.seat.get_keyboard().and_then(|keyboard| keyboard.current_focus()) else {
            return false;
        };
        if self.window_manager.is_toplevel_maximized(&surface) {
            let restored = self.window_manager.restore_maximized_toplevel(&surface);
            if restored {
                super::tiling::retile_active_workspace(self);
                self.reconcile_snap_assist_candidates();
                self.request_all_output_frames();
            }
            return restored;
        }
        self.minimize_window(&surface)
    }

    /// Minimizes every visible application except the currently focused window.
    pub fn minimize_other_windows(&mut self) -> bool {
        let active = self
            .seat
            .get_keyboard()
            .and_then(|keyboard| keyboard.current_focus());
        let surfaces: Vec<WlSurface> = self
            .window_manager
            .mapped_toplevels()
            .map(|surface| surface.wl_surface().clone())
            .filter(|surface| active.as_ref() != Some(surface))
            .collect();
        let mut changed = false;
        for surface in surfaces {
            changed |= self.minimize_window(&surface);
        }
        changed
    }

    /// Restores all minimized applications on the active workspace.
    pub fn restore_active_workspace_minimized_windows(&mut self) -> bool {
        let surfaces = self.window_manager.minimized_toplevels();
        let mut changed = false;
        for surface in surfaces {
            changed |= self.restore_minimized_window(&surface);
        }
        changed
    }

    /// Returns minimized application surfaces and workspace identities for Dock entries.
    pub fn minimized_windows_for_dock(&self) -> Vec<(usize, WlSurface)> {
        self.window_manager.all_minimized_toplevels()
    }

    /// Restores a minimized window from the Dock, switching workspace when needed.
    pub fn restore_minimized_window(&mut self, surface: &WlSurface) -> bool {
        let target_workspace = self
            .window_manager
            .all_minimized_toplevels()
            .into_iter()
            .find_map(|(workspace, candidate)| (candidate == *surface).then_some(workspace));
        let Some(target_workspace) = target_workspace else {
            return false;
        };
        if target_workspace != self.window_manager.active_workspace()
            && !self.switch_workspace(target_workspace)
        {
            return false;
        }
        if !self.window_manager.restore_minimized_toplevel(surface) {
            return false;
        }
        self.window_manager.raise_toplevel(surface);
        super::tiling::retile_active_workspace(self);
        self.reconcile_snap_assist_candidates();
        self.focus_surface(Some(surface.clone()));
        self.refresh_pointer_focus_at_current_location();
        self.request_all_output_frames();
        true
    }

    /// Activates the exact window selected from a Dock preview.
    ///
    /// The stable Dock identity is resolved by WindowManager; minimized
    /// windows use the existing restore path, while visible windows switch
    /// workspace, raise and receive keyboard focus.
    pub fn activate_dock_window(&mut self, window_id: u64) -> bool {
        let Some((workspace, surface, minimized)) =
            self.window_manager.dock_window_target(window_id)
        else {
            return false;
        };

        if minimized {
            return self.restore_minimized_window(&surface);
        }

        if workspace != self.window_manager.active_workspace() && !self.switch_workspace(workspace)
        {
            return false;
        }

        if !self.window_manager.raise_toplevel(&surface) {
            return false;
        }
        self.focus_surface(Some(surface));
        self.refresh_pointer_focus_at_current_location();
        self.request_all_output_frames();
        true
    }

    /// Toggles maximize/restore using the logical bounds of the window's output.
    pub fn toggle_window_maximized(&mut self, surface: &WlSurface) -> bool {
        if self.window_manager.is_toplevel_maximized(surface) {
            let restored = self.window_manager.restore_maximized_toplevel(surface);
            if restored {
                super::tiling::retile_active_workspace(self);
                self.reconcile_snap_assist_candidates();
                self.request_all_output_frames();
            }
            return restored;
        }

        let Some(((x, y), _)) = self.window_manager.mapped_toplevel_drag_geometry(surface) else {
            return false;
        };
        let area = self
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
                let contains = i64::from(x) >= origin.x
                    && i64::from(y) >= origin.y
                    && i64::from(x) < origin.x.saturating_add(i64::from(size.width))
                    && i64::from(y) < origin.y.saturating_add(i64::from(size.height));
                contains
                    .then(|| {
                        crate::tiling::TileRect::new(origin.x, origin.y, size.width, size.height)
                    })
                    .flatten()
            })
            .or_else(|| {
                self.output_manager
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
                        crate::tiling::TileRect::new(origin.x, origin.y, size.width, size.height)
                    })
            });
        let Some(area) = area else {
            return false;
        };
        let changed = self.window_manager.maximize_toplevel(surface, area);
        if changed {
            self.request_all_output_frames();
            self.reconcile_snap_assist_candidates();
        }
        changed
    }

    /// Sends the standard XDG close request to the selected application.
    pub fn close_window(&mut self, surface: &WlSurface) -> bool {
        self.window_manager.close_toplevel(surface)
    }

    /// Returns the zero-based index of the active virtual workspace.
    pub fn active_workspace(&self) -> usize {
        self.window_manager.active_workspace()
    }

    /// Switches the visible scene to a workspace by its zero-based index.
    ///
    /// Returns `false` when the index is outside the four-workspace set.
    /// Keyboard focus is moved to a mapped surface on the new workspace.
    pub fn switch_workspace(&mut self, workspace: usize) -> bool {
        if workspace >= crate::window_manager::WindowManager::WORKSPACE_COUNT {
            return false;
        }
        let previous_workspace = self.window_manager.active_workspace();
        if previous_workspace == workspace {
            return false;
        }
        self.desktop_selections[previous_workspace] = self.desktop_selection.selected_item();
        if !self.window_manager.switch_workspace(workspace) {
            return false;
        }
        // Snap Assist is scoped to the workspace that produced its candidates.
        // Clear it only after the window manager has accepted the transition.
        self.snap_assist = None;
        // Keep desktop appearance and visible application surfaces on the
        // same workspace identity before scheduling the next frame.
        if !self.desktop_manager.switch_workspace(workspace) {
            tracing::error!(
                workspace,
                "Desktop appearance rejected a valid window workspace"
            );
            return false;
        }

        let active_workspace = self.window_manager.active_workspace();
        self.desktop_selection
            .set_selected_item(self.desktop_selections[active_workspace].clone());
        let now = std::time::Instant::now();
        self.workspace_osd_until = Some(now + std::time::Duration::from_millis(2500));
        self.workspace_transition = Some((
            now,
            if workspace > previous_workspace {
                1
            } else {
                -1
            },
        ));
        let selection_interaction = match self.desktop_selections[active_workspace].clone() {
            Some(id) => DesktopInteraction::DesktopItemSelected { id },
            None => DesktopInteraction::DesktopSelectionCleared,
        };
        if self
            .desktop_interactions
            .send(selection_interaction)
            .is_err()
        {
            tracing::debug!("Shell workspace-selection receiver is no longer available");
        }
        super::tiling::retile_active_workspace(self);
        self.focus_surface(self.window_manager.active_workspace_surface());
        self.refresh_pointer_focus_at_current_location();
        self.request_all_output_frames();
        if let Ok(index) = u8::try_from(self.window_manager.active_workspace())
            && self
                .desktop_interactions
                .send(DesktopInteraction::WorkspaceChanged { index })
                .is_err()
        {
            tracing::debug!("Shell workspace receiver is no longer available");
        }

        true
    }

    /// Imports changed Shell preferences on the compositor thread.
    ///
    /// The revision check avoids locking the shared settings store on every
    /// output frame and applies a complete four-workspace snapshot atomically.
    pub(crate) fn sync_tiling_settings(&mut self) {
        let revision = self.tiling_settings.revision();
        let window_revision = self.tiling_settings.window_management().revision();
        if self.tiling_settings_initialized
            && revision == self.tiling_settings_revision
            && window_revision == self.window_management_revision
        {
            return;
        }

        let snapshot = self.tiling_settings.snapshot();
        let window_preferences = self.tiling_settings.window_management().snapshot();
        let mut active_changed = false;
        for (index, settings) in snapshot.into_iter().enumerate() {
            let stored_mode = match settings.mode {
                aurea_desktop_api::tiling::TilingMode::Automatic => {
                    crate::tiling::TilingMode::Automatic
                }
                aurea_desktop_api::tiling::TilingMode::Manual => crate::tiling::TilingMode::Manual,
                aurea_desktop_api::tiling::TilingMode::Stacking => {
                    crate::tiling::TilingMode::Stacking
                }
                aurea_desktop_api::tiling::TilingMode::Floating => {
                    crate::tiling::TilingMode::Floating
                }
            };
            // The global mode selector remains intact. This switch only
            // controls whether Automatic mode is currently applied.
            let mode = if window_preferences.automatic_tiling_enabled[index] {
                if stored_mode == crate::tiling::TilingMode::Floating {
                    crate::tiling::TilingMode::Automatic
                } else {
                    stored_mode
                }
            } else if stored_mode == crate::tiling::TilingMode::Automatic {
                crate::tiling::TilingMode::Floating
            } else {
                stored_mode
            };
            let config = crate::tiling::TilingConfig {
                mode,
                axis: match settings.axis {
                    aurea_desktop_api::tiling::TilingAxis::Horizontal => {
                        crate::tiling::SplitAxis::Horizontal
                    }
                    aurea_desktop_api::tiling::TilingAxis::Vertical => {
                        crate::tiling::SplitAxis::Vertical
                    }
                },
                master_ratio: crate::tiling::SplitRatio::new(settings.master_ratio)
                    .unwrap_or(crate::tiling::SplitRatio::EVEN),
                gap: i32::from(settings.gap),
            };
            if self.tiling_configs[index] != config {
                self.tiling_configs[index] = config;
                active_changed |= index == self.window_manager.active_workspace();
            }
        }
        self.tiling_settings_revision = revision;
        self.window_management_revision = window_revision;
        self.tiling_settings_initialized = true;

        // Enabling Automatic Tiling applies the selected policy to the
        // active workspace. Disabling it resolves to Floating without moving
        // existing windows; a global Snap-only change leaves layouts untouched.
        if active_changed {
            super::tiling::retile_active_workspace(self);
            self.reconcile_snap_assist_candidates();
            self.request_all_output_frames();
        }
    }

    /// Returns the tiling preferences for a workspace.
    ///
    /// Invalid workspace indices return None.
    pub fn workspace_tiling_config(&self, workspace: usize) -> Option<crate::tiling::TilingConfig> {
        self.tiling_configs.get(workspace).copied()
    }

    /// Sets the tiling preferences for one workspace and reapplies its layout
    /// immediately when that workspace is active.
    pub fn set_workspace_tiling_config(
        &mut self,
        workspace: usize,
        config: crate::tiling::TilingConfig,
    ) -> bool {
        let Some(current) = self.tiling_configs.get_mut(workspace) else {
            return false;
        };
        // Pointer-driven divider motion can deliver many samples with the
        // same per-mille ratio. Treat them as successful no-ops so we do not
        // publish duplicate settings revisions or send redundant XDG configures.
        if *current == config {
            return true;
        }
        *current = config;
        let shared = aurea_desktop_api::tiling::WorkspaceTilingSettings {
            mode: match config.mode {
                crate::tiling::TilingMode::Automatic => {
                    aurea_desktop_api::tiling::TilingMode::Automatic
                }
                crate::tiling::TilingMode::Manual => aurea_desktop_api::tiling::TilingMode::Manual,
                crate::tiling::TilingMode::Stacking => {
                    aurea_desktop_api::tiling::TilingMode::Stacking
                }
                crate::tiling::TilingMode::Floating => {
                    aurea_desktop_api::tiling::TilingMode::Floating
                }
            },
            axis: match config.axis {
                crate::tiling::SplitAxis::Horizontal => {
                    aurea_desktop_api::tiling::TilingAxis::Horizontal
                }
                crate::tiling::SplitAxis::Vertical => {
                    aurea_desktop_api::tiling::TilingAxis::Vertical
                }
            },
            master_ratio: config.master_ratio.per_mille(),
            gap: config.gap.clamp(0, 128) as u16,
        };
        self.tiling_settings.set_workspace(workspace, shared);
        self.tiling_settings_revision = self.tiling_settings.revision();
        if workspace == self.window_manager.active_workspace() {
            super::tiling::retile_active_workspace(self);
            self.reconcile_snap_assist_candidates();
            self.request_all_output_frames();
        }
        true
    }

    /// Changes the tiling policy for one workspace while preserving its
    /// other geometry preferences.
    pub fn set_workspace_tiling_mode(
        &mut self,
        workspace: usize,
        mode: crate::tiling::TilingMode,
    ) -> bool {
        let Some(mut config) = self.workspace_tiling_config(workspace) else {
            return false;
        };
        config.mode = mode;
        self.set_workspace_tiling_config(workspace, config)
    }

    /// Sets a validated master split ratio for one workspace.
    pub fn set_workspace_tiling_ratio(&mut self, workspace: usize, per_mille: u16) -> bool {
        let Some(ratio) = crate::tiling::SplitRatio::new(per_mille) else {
            return false;
        };
        let Some(mut config) = self.workspace_tiling_config(workspace) else {
            return false;
        };
        config.master_ratio = ratio;
        self.set_workspace_tiling_config(workspace, config)
    }

    /// Sets the split orientation for one workspace.
    pub fn set_workspace_tiling_axis(
        &mut self,
        workspace: usize,
        axis: crate::tiling::SplitAxis,
    ) -> bool {
        let Some(mut config) = self.workspace_tiling_config(workspace) else {
            return false;
        };
        config.axis = axis;
        self.set_workspace_tiling_config(workspace, config)
    }

    /// Sets the inner and outer tile gap in logical pixels.
    ///
    /// Values are bounded to 0..=128 logical pixels by the layout engine.
    pub fn set_workspace_tiling_gap(&mut self, workspace: usize, gap: i32) -> bool {
        let Some(mut config) = self.workspace_tiling_config(workspace) else {
            return false;
        };
        config.gap = gap.clamp(0, 128);
        self.set_workspace_tiling_config(workspace, config)
    }

    /// Swaps two windows in the tile order without changing their visual
    /// stacking order. Both windows must be mapped on the active workspace.
    pub fn swap_tiling_order(&mut self, first: &WlSurface, second: &WlSurface) -> bool {
        if !self.window_manager.swap_tiling_order(first, second) {
            return false;
        }
        super::tiling::retile_active_workspace(self);
        self.reconcile_snap_assist_candidates();
        self.request_all_output_frames();
        true
    }

    /// Creates a tab group from two tiled windows in the active workspace.
    /// The compositor retains membership; presentation and tab hit testing are separate layers.
    pub fn create_tiling_tab_group(
        &mut self,
        first: &WlSurface,
        second: &WlSurface,
    ) -> Option<u64> {
        let id = self.window_manager.create_tab_group(first, second)?;
        super::tiling::retile_active_workspace(self);
        self.reconcile_snap_assist_candidates();
        self.request_all_output_frames();
        Some(id)
    }

    /// Adds an ungrouped tiled window to an existing active-workspace group.
    pub fn add_window_to_tiling_tab_group(&mut self, group_id: u64, surface: &WlSurface) -> bool {
        if !self.window_manager.add_to_tab_group(group_id, surface) {
            return false;
        }
        super::tiling::retile_active_workspace(self);
        self.reconcile_snap_assist_candidates();
        self.request_all_output_frames();
        true
    }

    /// Activates a tab and transfers keyboard focus to its window.
    pub fn activate_tiling_tab(&mut self, group_id: u64, surface: &WlSurface) -> bool {
        if !self
            .window_manager
            .activate_tab_group_member(group_id, surface)
        {
            return false;
        }
        self.window_manager.raise_toplevel(surface);
        self.reconcile_snap_assist_candidates();
        self.focus_surface(Some(surface.clone()));
        self.refresh_pointer_focus_at_current_location();
        self.request_all_output_frames();
        true
    }

    /// Removes a window from its tab group, dissolving groups with one member.
    pub fn detach_window_from_tiling_tab_group(&mut self, surface: &WlSurface) -> bool {
        if self.window_manager.detach_from_tab_group(surface).is_none() {
            return false;
        }
        self.reconcile_snap_assist_candidates();
        super::tiling::retile_active_workspace(self);
        self.request_all_output_frames();
        true
    }

    /// Returns tab-group snapshots for the active workspace.
    pub fn active_tiling_tab_groups(&self) -> Vec<crate::window_manager::TilingTabGroup> {
        self.window_manager
            .active_workspace_tab_groups()
            .cloned()
            .collect()
    }

    /// Changes the wallpaper for one workspace without affecting the others.
    ///
    /// The render loop observes the new asset on its next frame and decodes it
    /// through the existing asynchronous wallpaper runtime.
    pub fn set_workspace_wallpaper(
        &mut self,
        workspace: usize,
        asset: crate::desktop::WallpaperAsset,
        fit_mode: crate::desktop::WallpaperFitMode,
    ) -> bool {
        if !self
            .desktop_manager
            .set_workspace_wallpaper(workspace, asset, fit_mode)
        {
            return false;
        }
        self.request_all_output_frames();
        true
    }

    /// Requests a bounded logical size for a managed toplevel.
    ///
    /// The new dimensions are sent to the client through the XDG configure
    /// handshake. Returns false when the surface is not managed.
    pub fn resize_toplevel(&mut self, surface: &WlSurface, size: (i32, i32)) -> bool {
        let resized = self.window_manager.resize_toplevel(surface, size);
        if resized {
            self.reconcile_snap_assist_candidates();
        }
        resized
    }

    /// Moves a managed toplevel surface to a workspace by its zero-based index.
    ///
    /// Returns `false` when the surface is unmanaged or the workspace index
    /// is invalid. Focus is refreshed after a successful move.
    pub fn move_toplevel_to_workspace(&mut self, surface: &WlSurface, workspace: usize) -> bool {
        if !self
            .window_manager
            .move_toplevel_to_workspace(surface, workspace)
        {
            return false;
        }

        // Moving a proposed window away from the active workspace invalidates
        // its Snap Assist candidate; reconcile before the next scene is drawn.
        self.reconcile_snap_assist_candidates();
        self.focus_surface(self.window_manager.active_workspace_surface());
        self.refresh_pointer_focus_at_current_location();
        self.request_all_output_frames();

        true
    }
}
