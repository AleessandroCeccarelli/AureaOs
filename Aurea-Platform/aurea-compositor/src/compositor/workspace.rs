// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Virtual workspace operations and workspace-related window management.

use wayland_server::protocol::wl_surface::WlSurface;

use aurea_desktop_api::desktop_interaction::DesktopInteraction;

use super::AureaCompositor;

impl AureaCompositor {
    /// Persists wallpaper preferences and stable workspace identities.
    fn persist_workspace_wallpaper_and_registry(&self) {
        let Some(sink) = self.wallpaper_preferences_sink.as_ref() else {
            return;
        };
        let wallpapers = self.desktop_manager.wallpaper_preferences();
        if let Err(error) = sink.save_workspaces(&wallpapers) {
            tracing::warn!(%error, "Could not persist workspace wallpaper preferences");
        }
        let ordered_ids = self.windowing.window_manager.workspace_ids();
        let active_id = self.windowing.window_manager.active_workspace_id().get();
        if let Err(error) = sink.save_workspace_registry(
            &ordered_ids,
            active_id,
            self.windowing.window_manager.next_workspace_id(),
        ) {
            tracing::warn!(%error, "Could not persist stable workspace identities");
        }
    }

    /// Persists tiling preferences paired with their stable workspace identities.
    fn persist_workspace_tiling_preferences(&self) {
        let Some(sink) = self.wallpaper_preferences_sink.as_ref() else {
            return;
        };
        let ordered_ids = self.windowing.window_manager.workspace_ids();
        let tiling = self.windowing.tiling_settings.snapshot();
        let automatic = self
            .tiling_settings
            .window_management()
            .snapshot()
            .automatic_tiling_enabled;
        let preferences = ordered_ids
            .iter()
            .copied()
            .zip(tiling)
            .zip(automatic)
            .filter_map(|((workspace_id, settings), automatic_enabled)| {
                aurea_desktop_api::tiling::WorkspaceTilingPreference::new(
                    workspace_id,
                    settings,
                    automatic_enabled,
                )
            })
            .collect::<Vec<_>>();
        if preferences.len() == ordered_ids.len()
            && let Err(error) = sink.save_workspace_tiling(&preferences)
        {
            tracing::warn!(%error, "Could not persist workspace tiling preferences");
        }
    }

    /// Persists the complete set of workspace appearance, identity and tiling preferences.
    fn persist_workspace_wallpaper_preferences(&self) {
        self.persist_workspace_wallpaper_and_registry();
        self.persist_workspace_tiling_preferences();
    }

    /// Restores tiling preferences by stable workspace ID after registry restoration.
    pub fn restore_workspace_tiling_preferences(&mut self) -> bool {
        let Some(sink) = self.wallpaper_preferences_sink.as_ref() else {
            return false;
        };
        let preferences = match sink.load_workspace_tiling() {
            Ok(Some(preferences)) => preferences,
            Ok(None) => return true,
            Err(error) => {
                tracing::warn!(%error, "Workspace tiling preferences unavailable; retaining defaults");
                return false;
            }
        };
        let workspace_ids = self.windowing.window_manager.workspace_ids();
        let mut seen = std::collections::HashSet::new();
        if preferences.iter().any(|preference| {
            preference.workspace_id == 0
                || !seen.insert(preference.workspace_id)
                || !workspace_ids.contains(&preference.workspace_id)
        }) {
            tracing::warn!(
                "Workspace tiling preferences contain duplicate or unknown workspace IDs"
            );
            return false;
        }
        for preference in preferences {
            let Some(index) = workspace_ids
                .iter()
                .position(|id| *id == preference.workspace_id)
            else {
                continue;
            };
            if !self
                .tiling_settings
                .set_workspace(index, preference.settings)
                || !self
                    .tiling_settings
                    .window_management()
                    .set_automatic_tiling_enabled(index, preference.automatic_enabled)
            {
                tracing::warn!(
                    workspace_id = preference.workspace_id,
                    "Could not apply persisted workspace tiling preference"
                );
                return false;
            }
        }
        self.windowing.tiling_settings_initialized = false;
        self.sync_tiling_settings();
        true
    }

    /// Toggles Show Desktop while retaining an exact restore set.
    pub fn toggle_show_desktop(&mut self) -> bool {
        if !self.windowing.window_manager.toggle_show_desktop() {
            return false;
        }
        super::tiling::retile_active_workspace(self);
        self.reconcile_snap_assist_candidates();
        self.focus_surface(self.windowing.window_manager.active_workspace_surface());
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
        if !self.windowing.window_manager.raise_toplevel(&surface) {
            return false;
        }
        self.focus_surface(Some(surface));
        self.refresh_pointer_focus_at_current_location();
        self.request_all_output_frames();
        true
    }

    /// Minimizes a window into the Dock's running-app state without closing it.
    pub fn minimize_window(&mut self, surface: &WlSurface) -> bool {
        if !self.windowing.window_manager.minimize_toplevel(surface) {
            return false;
        }
        if let Some(window_id) = self.window_protocols.id_for_surface(surface)
            && self.windowing.native.window(window_id).is_some()
            && let Err(error) = self.windowing.native.minimize_window(window_id)
        {
            tracing::warn!(?window_id, ?error, "Native window service rejected minimize transition");
        }
        super::tiling::retile_active_workspace(self);
        self.reconcile_snap_assist_candidates();
        self.focus_surface(self.windowing.window_manager.active_workspace_surface());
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
        let Some(surface) = self
            .seat
            .get_keyboard()
            .and_then(|keyboard| keyboard.current_focus())
        else {
            return false;
        };
        let Some(((x, y), _)) = self.windowing.window_manager.mapped_toplevel_drag_geometry(&surface) else {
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
            });
        let Some(area) = area else {
            return false;
        };
        let half_width = area.width / 2;
        if half_width < crate::window_manager::WindowManager::MIN_WINDOW_WIDTH {
            return false;
        }
        let target_geometry = self
            .window_protocols
            .id_for_surface(&surface)
            .filter(|window_id| self.windowing.native.window(*window_id).is_some())
            .and_then(|window_id| {
                let work_area = aurea_windowing::WindowGeometry::new(
                    area.x,
                    area.y,
                    u32::try_from(area.width).ok()?,
                    u32::try_from(area.height).ok()?,
                );
                let edge = if right {
                    aurea_windowing::SnapEdge::Right
                } else {
                    aurea_windowing::SnapEdge::Left
                };
                match self.windowing.native.snap_window(window_id, work_area, edge) {
                    Ok(geometry) => Some(geometry),
                    Err(error) => {
                        tracing::warn!(
                            window_id = window_id.get(),
                            ?error,
                            "Native windowing rejected horizontal snap"
                        );
                        None
                    }
                }
            })
            .unwrap_or_else(|| {
                let target_x = if right {
                    area.x.saturating_add(half_width)
                } else {
                    area.x
                };
                let target_width = if right {
                    area.width - half_width
                } else {
                    half_width
                };
                aurea_windowing::WindowGeometry::new(
                    target_x,
                    area.y,
                    target_width as u32,
                    area.height as u32,
                )
            });
        if !self.windowing.window_manager.set_toplevel_floating(&surface, true)
            || !self.windowing.window_manager.set_toplevel_geometry(
                &surface,
                (target_geometry.x, target_geometry.y),
                (
                    target_geometry.size.width as i32,
                    target_geometry.size.height as i32,
                ),
            )
        {
            return false;
        }
        self.synchronize_native_window_geometry(&surface);
        self.windowing.window_manager.raise_toplevel(&surface);
        self.focus_surface(Some(surface));
        self.refresh_pointer_focus_at_current_location();
        self.request_all_output_frames();
        true
    }

    /// Snaps the focused window to the upper or lower half of its current output.
    pub fn snap_active_window_vertical_half(&mut self, bottom: bool) -> bool {
        let Some(surface) = self
            .seat
            .get_keyboard()
            .and_then(|keyboard| keyboard.current_focus())
        else {
            return false;
        };
        let Some(((x, y), (width, height))) =
            self.windowing.window_manager.mapped_toplevel_drag_geometry(&surface)
        else {
            return false;
        };
        let center_x = i64::from(x) + i64::from(width) / 2;
        let center_y = i64::from(y) + i64::from(height) / 2;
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
                let contains = center_x >= origin.x
                    && center_y >= origin.y
                    && center_x < origin.x.saturating_add(i64::from(size.width))
                    && center_y < origin.y.saturating_add(i64::from(size.height));
                contains.then_some((origin.x, origin.y, size.width, size.height))
            });
        let Some((output_x, output_y, output_width, output_height)) = area else {
            return false;
        };
        let Ok(output_width) = i32::try_from(output_width) else {
            return false;
        };
        let Ok(output_height) = i32::try_from(output_height) else {
            return false;
        };
        let Ok(output_x) = i32::try_from(output_x) else {
            return false;
        };
        let half_height = output_height / 2;
        if output_width < crate::window_manager::WindowManager::MIN_WINDOW_WIDTH
            || half_height < crate::window_manager::WindowManager::MIN_WINDOW_HEIGHT
        {
            return false;
        }
        let target_y = if bottom {
            output_y.saturating_add(i64::from(half_height))
        } else {
            output_y
        };
        let Ok(target_y) = i32::try_from(target_y) else {
            return false;
        };
        let target_height = if bottom {
            output_height - half_height
        } else {
            half_height
        };
        let target_geometry = self
            .window_protocols
            .id_for_surface(&surface)
            .filter(|window_id| self.windowing.native.window(*window_id).is_some())
            .and_then(|window_id| {
                let work_area = aurea_windowing::WindowGeometry::new(
                    output_x,
                    output_y,
                    u32::try_from(output_width).ok()?,
                    u32::try_from(output_height).ok()?,
                );
                let edge = if bottom {
                    aurea_windowing::SnapEdge::Bottom
                } else {
                    aurea_windowing::SnapEdge::Top
                };
                match self.windowing.native.snap_window(window_id, work_area, edge) {
                    Ok(geometry) => Some(geometry),
                    Err(error) => {
                        tracing::warn!(
                            window_id = window_id.get(),
                            ?error,
                            "Native windowing rejected vertical snap"
                        );
                        None
                    }
                }
            })
            .unwrap_or_else(|| {
                aurea_windowing::WindowGeometry::new(
                    output_x,
                    target_y,
                    output_width as u32,
                    target_height as u32,
                )
            });
        if !self.windowing.window_manager.set_toplevel_floating(&surface, true)
            || !self.windowing.window_manager.set_toplevel_geometry(
                &surface,
                (target_geometry.x, target_geometry.y),
                (
                    target_geometry.size.width as i32,
                    target_geometry.size.height as i32,
                ),
            )
        {
            return false;
        }
        self.synchronize_native_window_geometry(&surface);
        self.windowing.window_manager.raise_toplevel(&surface);
        self.focus_surface(Some(surface));
        self.refresh_pointer_focus_at_current_location();
        self.request_all_output_frames();
        true
    }

    /// Applies vertical maximize while preserving the original width and geometry.
    pub fn maximize_active_window_vertically(&mut self) -> bool {
        let Some(surface) = self
            .seat
            .get_keyboard()
            .and_then(|keyboard| keyboard.current_focus())
        else {
            return false;
        };
        if self.windowing.window_manager.is_toplevel_maximized(&surface) {
            return false;
        }
        let Some(((x, y), (width, height))) =
            self.windowing.window_manager.mapped_toplevel_drag_geometry(&surface)
        else {
            return false;
        };
        let center_x = i64::from(x) + i64::from(width) / 2;
        let center_y = i64::from(y) + i64::from(height) / 2;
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
                let contains = center_x >= origin.x
                    && center_y >= origin.y
                    && center_x < origin.x.saturating_add(i64::from(size.width))
                    && center_y < origin.y.saturating_add(i64::from(size.height));
                contains.then_some((origin.x, origin.y, size.width, size.height))
            });
        let Some((output_x, output_y, output_width, output_height)) = area else {
            return false;
        };
        let Ok(output_width) = i32::try_from(output_width) else {
            return false;
        };
        let Ok(output_height) = i32::try_from(output_height) else {
            return false;
        };
        let Ok(output_x_i32) = i32::try_from(output_x) else {
            return false;
        };
        let Ok(output_y) = i32::try_from(output_y) else {
            return false;
        };
        if output_width < crate::window_manager::WindowManager::MIN_WINDOW_WIDTH
            || output_height < crate::window_manager::WindowManager::MIN_WINDOW_HEIGHT
        {
            return false;
        }
        let target_width = width.min(output_width);
        let target_x = i64::from(x).clamp(
            i64::from(output_x_i32),
            i64::from(output_x_i32) + i64::from(output_width) - i64::from(target_width),
        );
        let Ok(target_x) = i32::try_from(target_x) else {
            return false;
        };
        let target_geometry = aurea_windowing::WindowGeometry::new(
            target_x,
            output_y,
            target_width as u32,
            output_height as u32,
        );
        let native_window_id = self.window_protocols.id_for_surface(&surface)
            .filter(|window_id| self.windowing.native.window(*window_id).is_some());
        if let Some(window_id) = native_window_id
            && let Err(error) = self.windowing.native.maximize_window_to_geometry(window_id, target_geometry)
        {
            tracing::warn!(?window_id, ?error, "Native window service rejected vertical maximize");
            return false;
        }

        let changed = self.windowing.window_manager.maximize_toplevel_vertically(
            &surface,
            (target_x, output_y),
            (target_width, output_height),
            (width, height),
        );
        if changed {
            self.synchronize_native_window_geometry(&surface);
            self.windowing.window_manager.raise_toplevel(&surface);
            self.focus_surface(Some(surface));
            self.refresh_pointer_focus_at_current_location();
            self.request_all_output_frames();
        } else if let Some(window_id) = native_window_id {
            let _ = self.windowing.native.restore_maximized_window(window_id);
        }
        changed
    }

    /// Restores the exact geometry saved by vertical maximize.
    pub fn restore_active_window_vertical_geometry(&mut self) -> bool {
        let Some(surface) = self
            .seat
            .get_keyboard()
            .and_then(|keyboard| keyboard.current_focus())
        else {
            return false;
        };
        let native_window_id = self.window_protocols.id_for_surface(&surface)
            .filter(|window_id| self.windowing.native.window(*window_id).is_some());
        let previous_native_geometry = native_window_id
            .and_then(|window_id| self.windowing.native.window(window_id).map(|window| window.geometry));
        if let Some(window_id) = native_window_id
            && let Err(error) = self.windowing.native.restore_maximized_window(window_id)
        {
            tracing::warn!(?window_id, ?error, "Native window service rejected vertical restore");
            return false;
        }

        let restored = self.window_manager.restore_toplevel_vertical_geometry(&surface);
        if restored {
            self.synchronize_native_window_geometry(&surface);
            self.refresh_pointer_focus_at_current_location();
            self.request_all_output_frames();
        } else if let (Some(window_id), Some(geometry)) = (native_window_id, previous_native_geometry) {
            let _ = self.windowing.native.maximize_window_to_geometry(window_id, geometry);
        }
        restored
    }

    /// Maximizes the focused window without toggling an already maximized one.
    pub fn maximize_active_window(&mut self) -> bool {
        let Some(surface) = self
            .seat
            .get_keyboard()
            .and_then(|keyboard| keyboard.current_focus())
        else {
            return false;
        };
        if self.windowing.window_manager.is_toplevel_maximized(&surface) {
            return true;
        }
        self.toggle_window_maximized(&surface)
    }

    /// Implements Win+Down: restore a maximized window, otherwise minimize it.
    pub fn minimize_or_restore_active_window(&mut self) -> bool {
        let Some(surface) = self
            .seat
            .get_keyboard()
            .and_then(|keyboard| keyboard.current_focus())
        else {
            return false;
        };
        if self.windowing.window_manager.is_toplevel_maximized(&surface) {
            return self.toggle_window_maximized(&surface);
        }
        self.minimize_window(&surface)
    }

    /// Moves the focused window to the nearest enabled output in the requested direction.
    /// Its center keeps the same relative position on the destination output; size is
    /// preserved unless the destination is too small to contain it. Maximized windows
    /// remain maximized on the destination output.
    pub fn move_active_window_to_adjacent_output(&mut self, right: bool) -> bool {
        let Some(surface) = self
            .seat
            .get_keyboard()
            .and_then(|keyboard| keyboard.current_focus())
        else {
            return false;
        };
        let Some(((window_x, window_y), (window_width, window_height))) =
            self.windowing.window_manager.mapped_toplevel_drag_geometry(&surface)
        else {
            return false;
        };

        let outputs: Vec<(i64, i64, i64, i64)> = self
            .output_manager
            .registry()
            .iter()
            .filter(|output| output.is_enabled())
            .filter_map(|output| {
                let bounds = self
                    .output_manager
                    .logical_bounds(output.id())
                    .ok()
                    .flatten()?;
                let origin = bounds.origin();
                let size = bounds.size();
                (size.width > 0 && size.height > 0).then_some((
                    origin.x,
                    origin.y,
                    i64::from(size.width),
                    i64::from(size.height),
                ))
            })
            .collect();
        if outputs.len() < 2 {
            return false;
        }

        let window_center_x = i64::from(window_x) + i64::from(window_width) / 2;
        let window_center_y = i64::from(window_y) + i64::from(window_height) / 2;
        let source_index = outputs
            .iter()
            .position(|(x, y, width, height)| {
                window_center_x >= *x
                    && window_center_x < x.saturating_add(*width)
                    && window_center_y >= *y
                    && window_center_y < y.saturating_add(*height)
            })
            .or_else(|| {
                outputs
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, (x, y, width, height))| {
                        let cx = x + width / 2;
                        let cy = y + height / 2;
                        (cx - window_center_x)
                            .abs()
                            .saturating_add((cy - window_center_y).abs())
                    })
                    .map(|(index, _)| index)
            });
        let Some(source_index) = source_index else {
            return false;
        };
        let (sx, sy, sw, sh) = outputs[source_index];
        let source_center_x = sx + sw / 2;
        let source_center_y = sy + sh / 2;

        let destination = outputs
            .iter()
            .enumerate()
            .filter(|(index, (x, _, width, _))| {
                *index != source_index
                    && if right {
                        x + width / 2 > source_center_x
                    } else {
                        x + width / 2 < source_center_x
                    }
            })
            .min_by_key(|(_, (x, y, width, height))| {
                let center_x = x + width / 2;
                let center_y = y + height / 2;
                let primary_gap = if right {
                    (*x - (sx + sw)).max(0)
                } else {
                    (sx - (x + width)).max(0)
                };
                let perpendicular = (center_y - source_center_y).abs();
                (
                    primary_gap,
                    perpendicular,
                    (center_x - source_center_x).abs(),
                )
            })
            .map(|(_, rect)| *rect);
        let Some((dx, dy, dw, dh)) = destination else {
            return false;
        };

        let source_area = aurea_windowing::WindowGeometry::new(
            match i32::try_from(sx) { Ok(value) => value, Err(_) => return false },
            match i32::try_from(sy) { Ok(value) => value, Err(_) => return false },
            match u32::try_from(sw) { Ok(value) => value, Err(_) => return false },
            match u32::try_from(sh) { Ok(value) => value, Err(_) => return false },
        );
        let destination_area = aurea_windowing::WindowGeometry::new(
            match i32::try_from(dx) { Ok(value) => value, Err(_) => return false },
            match i32::try_from(dy) { Ok(value) => value, Err(_) => return false },
            match u32::try_from(dw) { Ok(value) => value, Err(_) => return false },
            match u32::try_from(dh) { Ok(value) => value, Err(_) => return false },
        );
        let native_window_id = self.window_protocols.id_for_surface(&surface)
            .filter(|window_id| self.windowing.native.window(*window_id).is_some());
        let native_geometry = if let Some(window_id) = native_window_id {
            match self.windowing.native.relocate_window_between_work_areas(
                window_id,
                source_area,
                destination_area,
            ) {
                Ok(geometry) => Some(geometry),
                Err(error) => {
                    tracing::warn!(?window_id, ?error, "Native window service rejected output relocation");
                    return false;
                }
            }
        } else {
            None
        };
        let native_restore_geometry = native_window_id
            .and_then(|window_id| self.windowing.native.restore_geometry(window_id));

        let was_maximized = self.windowing.window_manager.is_toplevel_maximized(&surface);
        if was_maximized && !self.windowing.window_manager.restore_maximized_toplevel(&surface) {
            return false;
        }
        let target_geometry = if was_maximized {
            native_restore_geometry.or_else(|| {
                self.windowing.window_manager.mapped_toplevel_drag_geometry(&surface)
                    .and_then(|((x, y), (width, height))| {
                        Some(aurea_windowing::WindowGeometry::new(x, y, width as u32, height as u32))
                    })
            })
        } else {
            native_geometry.or_else(|| {
                self.windowing.window_manager.mapped_toplevel_drag_geometry(&surface)
                    .and_then(|((x, y), (width, height))| {
                        Some(aurea_windowing::WindowGeometry::new(x, y, width as u32, height as u32))
                    })
            })
        };
        let Some(target_geometry) = target_geometry else {
            return false;
        };

        if !self.windowing.window_manager.set_toplevel_floating(&surface, true)
            || !self.windowing.window_manager.set_toplevel_geometry(
                &surface,
                (target_geometry.x, target_geometry.y),
                (
                    target_geometry.size.width as i32,
                    target_geometry.size.height as i32,
                ),
            )
        {
            return false;
        }
        if was_maximized {
            let Some(target_area) = crate::tiling::TileRect::new(
                destination_area.x,
                destination_area.y,
                destination_area.size.width as i32,
                destination_area.size.height as i32,
            ) else {
                return false;
            };
            if !self.windowing.window_manager.maximize_toplevel(&surface, target_area) {
                return false;
            }
        }
        if let Some(window_id) = native_window_id
            && was_maximized
            && let Err(error) = self.windowing.native.maximize_window(window_id, destination_area)
        {
            tracing::warn!(?window_id, ?error, "Native window service could not retain maximized state on destination output");
            return false;
        }
        if let Some(window_id) = native_window_id
            && !was_maximized
            && let Err(error) = self.windowing.native.set_geometry(window_id, target_geometry)
        {
            tracing::warn!(?window_id, ?error, "Native window service rejected relocated geometry");
            return false;
        }
        self.windowing.window_manager.raise_toplevel(&surface);
        self.focus_surface(Some(surface));
        self.refresh_pointer_focus_at_current_location();
        self.reconcile_snap_assist_candidates();
        self.request_all_output_frames();
        true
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
        let surfaces = self.windowing.window_manager.minimized_toplevels();
        let mut changed = false;
        for surface in surfaces {
            changed |= self.restore_minimized_window(&surface);
        }
        changed
    }

    /// Returns minimized application surfaces and workspace identities for Dock entries.
    pub fn minimized_windows_for_dock(&self) -> Vec<(usize, WlSurface)> {
        self.windowing.window_manager.all_minimized_toplevels()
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
        if target_workspace != self.windowing.window_manager.active_workspace()
            && !self.switch_workspace(target_workspace)
        {
            return false;
        }
        if !self.windowing.window_manager.restore_minimized_toplevel(surface) {
            return false;
        }
        if let Some(window_id) = self.window_protocols.id_for_surface(surface)
            && self.windowing.native.window(window_id).is_some()
            && let Err(error) = self.windowing.native.restore_window(window_id)
        {
            tracing::warn!(?window_id, ?error, "Native window service rejected restore transition");
        }
        self.windowing.window_manager.raise_toplevel(surface);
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
            self.windowing.window_manager.dock_window_target(window_id)
        else {
            return false;
        };

        if minimized {
            return self.restore_minimized_window(&surface);
        }

        if workspace != self.windowing.window_manager.active_workspace() && !self.switch_workspace(workspace)
        {
            return false;
        }

        if !self.windowing.window_manager.raise_toplevel(&surface) {
            return false;
        }
        self.focus_surface(Some(surface));
        self.refresh_pointer_focus_at_current_location();
        self.request_all_output_frames();
        true
    }

    /// Toggles maximize/restore using the logical bounds of the window's output.
    pub fn toggle_window_maximized(&mut self, surface: &WlSurface) -> bool {
        if self.windowing.window_manager.is_toplevel_maximized(surface) {
            // Restore geometry is authoritative in aurea-windowing. Apply it
            // before asking the transitional protocol adapter to emit XDG configure.
            if let Some(window_id) = self.window_protocols.id_for_surface(surface)
                && self.windowing.native.window(window_id).is_some()
                && let Err(error) = self.windowing.native.restore_maximized_window(window_id)
            {
                tracing::warn!(?window_id, ?error, "Native window service rejected maximize restore");
                return false;
            }
            let restored = self.windowing.window_manager.restore_maximized_toplevel(surface);
            if restored {
                self.synchronize_native_window_geometry(surface);
                super::tiling::retile_active_workspace(self);
                self.reconcile_snap_assist_candidates();
                self.request_all_output_frames();
            }
            return restored;
        }

        let Some(((x, y), _)) = self.windowing.window_manager.mapped_toplevel_drag_geometry(surface) else {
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
                        crate::tiling::TileRect::new(origin.x, origin.y, size.width, size.height)
                    })
            });
        let Some(area) = area else {
            return false;
        };
        let native_window_id = self.window_protocols.id_for_surface(surface)
            .filter(|window_id| self.windowing.native.window(*window_id).is_some());
        if let Some(window_id) = native_window_id {
            let native_area = aurea_windowing::WindowGeometry::new(
                area.x,
                area.y,
                area.width as u32,
                area.height as u32,
            );
            if let Err(error) = self.windowing.native.maximize_window(window_id, native_area) {
                tracing::warn!(?window_id, ?error, "Native window service rejected maximize transition");
                return false;
            }
        }

        // The legacy manager is now only the XDG configure adapter for this
        // already-decided native geometry transition.
        let changed = self.windowing.window_manager.maximize_toplevel(surface, area);
        if changed {
            self.synchronize_native_window_geometry(surface);
        } else if let Some(window_id) = native_window_id {
            // Avoid retaining a native maximize record if the protocol adapter
            // could not accept the configure transition.
            let _ = self.windowing.native.restore_maximized_window(window_id);
        }
        if changed {
            self.request_all_output_frames();
            self.reconcile_snap_assist_candidates();
        }
        changed
    }

    /// Sends the standard XDG close request to the selected application.
    pub fn close_window(&mut self, surface: &WlSurface) -> bool {
        self.windowing.window_manager.close_toplevel(surface)
    }

    /// Returns the zero-based index of the active virtual workspace.
    pub fn active_workspace(&self) -> usize {
        self.windowing.window_manager.active_workspace()
    }

    /// Extends all compositor-owned workspace state without publishing UI events.
    fn append_workspace_state(&mut self) -> Option<usize> {
        let count = self.windowing.window_manager.workspace_count();
        if count >= crate::window_manager::WorkspaceRegistry::MAX_WORKSPACES
            || self.windowing.tiling_configs.len() != count
            || self.windowing.desktop_items.len() != count
            || self.windowing.desktop_selections.len() != count
            || self.windowing.workspace_state_ids.len() != count
            || self.desktop_manager.workspace_count() != count
            || self.windowing.tiling_settings.snapshot().len() != count
        {
            return None;
        }

        // All capacity and alignment checks happen before the registry mutates.
        // The remaining append operations are bounded Vec pushes with reserved
        // capacity managed by the standard allocator.
        let index = self.windowing.window_manager.create_workspace()?;
        let native_workspace = self.windowing.native.create_workspace().ok()?;
        let stable_id = self.windowing.window_manager.workspace_id_at(index)?.get();
        if native_workspace.get() != stable_id {
            tracing::error!(
                native_workspace_id = native_workspace.get(),
                legacy_workspace_id = stable_id,
                "Native and transitional workspace identity allocators diverged"
            );
            return None;
        }
        if !self.windowing.tiling_settings.append_workspace() {
            tracing::error!("Shared tiling settings rejected workspace creation");
            return None;
        }
        if !self.desktop_manager.append_workspace() {
            tracing::error!("Desktop appearance rejected workspace creation");
            return None;
        }
        self.windowing.tiling_configs
            .push(crate::tiling::TilingConfig::default());
        self.windowing.desktop_items.push(super::DesktopItemsManager::default());
        self.windowing.desktop_selections.push(None);
        self.windowing.workspace_state_ids.push(stable_id);
        Some(index)
    }

    /// Restores the persisted workspace count before the first desktop frame.
    /// Existing initial workspaces keep their identities and ordering.
    pub fn restore_workspace_count(&mut self, count: usize) -> bool {
        if !(crate::window_manager::WorkspaceRegistry::MIN_WORKSPACES
            ..=crate::window_manager::WorkspaceRegistry::MAX_WORKSPACES)
            .contains(&count)
        {
            return false;
        }
        while self.windowing.window_manager.workspace_count() > count {
            let last = self.windowing.window_manager.workspace_count() - 1;
            if self.remove_workspace(last).is_none() {
                return false;
            }
        }
        while self.windowing.window_manager.workspace_count() < count {
            if self.append_workspace_state().is_none() {
                return false;
            }
        }
        if !self.windowing.window_manager.switch_workspace(0) || !self.desktop_manager.switch_workspace(0) {
            return false;
        }
        if let Err(error) = self
            .window_management_store
            .set(self.windowing.tiling_settings.window_management().snapshot())
        {
            tracing::warn!(%error, "Could not persist restored workspace window preferences");
        }
        self.persist_workspace_wallpaper_and_registry();
        let count = self.windowing.window_manager.workspace_count();
        let _ = self
            .desktop_interactions
            .send(DesktopInteraction::WorkspaceChanged {
                workspace_id: self.windowing.window_manager.active_workspace_id().get(),
                index: 0,
                count: count as u8,
            });
        self.windowing.snap_assist = None;
        self.windowing.workspace_osd_until = None;
        self.windowing.workspace_transition = None;
        true
    }

    /// Restores stable workspace IDs, ordering and active selection before clients connect.
    pub fn restore_workspace_registry(
        &mut self,
        ids: &[u64],
        active_id: u64,
        next_id: u64,
    ) -> bool {
        let Some(registry) =
            crate::window_manager::WorkspaceRegistry::from_persisted(ids, active_id, next_id)
        else {
            return false;
        };
        if !self.restore_workspace_count(ids.len()) {
            return false;
        }
        let Some(active_index) = registry.index_of(registry.active()) else {
            return false;
        };
        let ordered_ids = registry.ordered_ids();
        if self
            .windowing
            .native
            .restore_workspace_registry(&ordered_ids, active_id, next_id)
            .is_err()
        {
            return false;
        }
        if !self.windowing.window_manager.restore_workspace_registry(registry) {
            return false;
        }
        if !self.desktop_manager.switch_workspace(active_index) {
            return false;
        }
        self.windowing.workspace_state_ids = ordered_ids;
        self.persist_workspace_wallpaper_and_registry();
        let _ = self
            .desktop_interactions
            .send(DesktopInteraction::WorkspaceChanged {
                workspace_id: active_id,
                index: active_index as u8,
                count: ids.len() as u8,
            });
        self.windowing.snap_assist = None;
        self.windowing.workspace_osd_until = None;
        self.windowing.workspace_transition = None;
        true
    }

    /// Creates a fully initialized virtual workspace and activates it.
    pub fn create_workspace(&mut self) -> Option<usize> {
        let index = self.append_workspace_state()?;
        if let Err(error) = self
            .window_management_store
            .set(self.windowing.tiling_settings.window_management().snapshot())
        {
            tracing::warn!(%error, "Could not persist new workspace window preferences");
        }
        self.persist_workspace_wallpaper_preferences();
        self.windowing.snap_assist = None;
        self.windowing.workspace_osd_until =
            Some(std::time::Instant::now() + std::time::Duration::from_millis(2500));
        if let Ok(index) = u8::try_from(index) {
            let _ = self
                .desktop_interactions
                .send(DesktopInteraction::WorkspaceChanged {
                    workspace_id: self.windowing.window_manager.active_workspace_id().get(),
                    index,
                    count: self.windowing.window_manager.workspace_count() as u8,
                });
        }
        self.request_all_output_frames();
        Some(index)
    }

    /// Removes a workspace, moving its windows to the active replacement.
    ///
    /// The last workspace cannot be removed. Per-workspace state is shifted
    /// together so no settings, wallpaper or desktop selection becomes orphaned.
    pub fn remove_workspace(&mut self, workspace: usize) -> Option<usize> {
        let count = self.windowing.window_manager.workspace_count();
        if count <= crate::window_manager::WorkspaceRegistry::MIN_WORKSPACES
            || workspace >= count
            || self.windowing.tiling_configs.len() != count
            || self.windowing.desktop_items.len() != count
            || self.windowing.desktop_selections.len() != count
            || self.windowing.workspace_state_ids.len() != count
            || self.desktop_manager.workspace_count() != count
            || self.windowing.tiling_settings.snapshot().len() != count
        {
            return None;
        }

        let active_id = self.windowing.window_manager.active_workspace_id().get();
        let active_before = self.workspace_index_by_id(active_id)?;
        let selection = self.desktop_selection.selected_item();
        self.windowing.desktop_selections[active_before] = selection;
        let removed_workspace_id = self.windowing.window_manager.workspace_id_at(workspace)?.get();
        let native_removed_id = aurea_windowing::WorkspaceId::new(removed_workspace_id)?;
        let native_replacement = self.windowing.native.remove_workspace(native_removed_id).ok()?;
        let active_after = self.windowing.window_manager.remove_workspace(workspace)?;
        let replacement_id = self.windowing.window_manager.active_workspace_id().get();
        if native_replacement.get() != replacement_id {
            tracing::error!(
                native_replacement_id = native_replacement.get(),
                legacy_replacement_id = replacement_id,
                "Native and transitional workspace removal selected different replacements"
            );
            return None;
        }
        if !self.windowing.tiling_settings.remove_workspace(workspace) {
            tracing::error!(
                workspace,
                "Shared tiling settings rejected workspace removal"
            );
            return None;
        }
        if !self
            .desktop_manager
            .remove_workspace(workspace, active_after)
        {
            tracing::error!(workspace, "Desktop appearance rejected workspace removal");
            return None;
        }
        if let Err(error) = self
            .window_management_store
            .set(self.windowing.tiling_settings.window_management().snapshot())
        {
            tracing::warn!(%error, workspace, "Could not persist removed workspace window preferences");
        }
        self.windowing.tiling_configs.remove(workspace);
        self.windowing.desktop_items.remove(workspace);
        self.persist_workspace_wallpaper_preferences();
        self.windowing.desktop_selections.remove(workspace);
        self.windowing.workspace_state_ids.remove(workspace);
        self.desktop_selection
            .set_selected_item(self.windowing.desktop_selections[active_after].clone());
        self.windowing.snap_assist = None;
        self.windowing.workspace_transition = Some((std::time::Instant::now(), 1));
        self.windowing.workspace_osd_until =
            Some(std::time::Instant::now() + std::time::Duration::from_millis(2500));
        super::tiling::retile_active_workspace(self);
        self.focus_surface(self.windowing.window_manager.active_workspace_surface());
        self.refresh_pointer_focus_at_current_location();
        if let Ok(index) = u8::try_from(active_after) {
            let _ = self
                .desktop_interactions
                .send(DesktopInteraction::WorkspaceChanged {
                    workspace_id: self.windowing.window_manager.active_workspace_id().get(),
                    index,
                    count: self.windowing.window_manager.workspace_count() as u8,
                });
        }
        self.request_all_output_frames();
        Some(active_after)
    }

    /// Switches the visible scene to a workspace by its zero-based index.
    ///
    /// Returns `false` when the index is outside the current workspace set.
    /// Keyboard focus is moved to a mapped surface on the new workspace.
    pub fn switch_workspace(&mut self, workspace: usize) -> bool {
        if workspace >= self.windowing.window_manager.workspace_count() {
            return false;
        }
        let previous_workspace = self.windowing.window_manager.active_workspace();
        if previous_workspace == workspace {
            return false;
        }
        let previous_id = self.windowing.window_manager.active_workspace_id().get();
        let Some(previous_state_index) = self.workspace_index_by_id(previous_id) else {
            return false;
        };
        self.windowing.desktop_selections[previous_state_index] = self.desktop_selection.selected_item();
        let Some(native_workspace_id) = self
            .windowing
            .window_manager
            .workspace_id_at(workspace)
            .and_then(|id| aurea_windowing::WorkspaceId::new(id.get()))
        else {
            return false;
        };
        // Both registries are validated against the same persisted stable IDs.
        // The native service changes its active workspace before rendering;
        // the legacy manager is retained only for transitional protocol policy.
        if self
            .windowing
            .native
            .switch_workspace(native_workspace_id)
            .is_err()
        {
            return false;
        }
        if !self.windowing.window_manager.switch_workspace(workspace) {
            return false;
        }
        // Snap Assist is scoped to the workspace that produced its candidates.
        // Clear it only after the window manager has accepted the transition.
        self.windowing.snap_assist = None;
        // Keep desktop appearance and visible application surfaces on the
        // same workspace identity before scheduling the next frame.
        if !self.desktop_manager.switch_workspace(workspace) {
            tracing::error!(
                workspace,
                "Desktop appearance rejected a valid window workspace"
            );
            return false;
        }

        let active_workspace_id = self.windowing.window_manager.active_workspace_id().get();
        let Some(active_state_index) = self.workspace_index_by_id(active_workspace_id) else {
            return false;
        };
        self.desktop_selection
            .set_selected_item(self.windowing.desktop_selections[active_state_index].clone());
        self.persist_workspace_wallpaper_preferences();
        let now = std::time::Instant::now();
        self.windowing.workspace_osd_until = Some(now + std::time::Duration::from_millis(2500));
        self.windowing.workspace_transition = Some((
            now,
            if workspace > previous_workspace {
                1
            } else {
                -1
            },
        ));
        let selection_interaction = match self.windowing.desktop_selections[active_state_index].clone() {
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
        self.focus_surface(self.windowing.window_manager.active_workspace_surface());
        self.refresh_pointer_focus_at_current_location();
        self.request_all_output_frames();
        if let Ok(index) = u8::try_from(self.windowing.window_manager.active_workspace())
            && self
                .desktop_interactions
                .send(DesktopInteraction::WorkspaceChanged {
                    workspace_id: self.windowing.window_manager.active_workspace_id().get(),
                    index,
                    count: self.windowing.window_manager.workspace_count() as u8,
                })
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
        let revision = self.windowing.tiling_settings.revision();
        let window_revision = self.windowing.tiling_settings.window_management().revision();
        if self.windowing.tiling_settings_initialized
            && revision == self.windowing.tiling_settings_revision
            && window_revision == self.windowing.window_management_revision
        {
            return;
        }

        let snapshot = self.windowing.tiling_settings.snapshot();
        let window_preferences = self.windowing.tiling_settings.window_management().snapshot();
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
            if self.windowing.tiling_configs[index] != config {
                self.windowing.tiling_configs[index] = config;
                active_changed |= index == self.windowing.window_manager.active_workspace();
            }
        }
        self.windowing.tiling_settings_revision = revision;
        self.windowing.window_management_revision = window_revision;
        self.windowing.tiling_settings_initialized = true;

        // Enabling Automatic Tiling applies the selected policy to the
        // active workspace. Disabling it resolves to Floating without moving
        // existing windows; a global Snap-only change leaves layouts untouched.
        if active_changed {
            super::tiling::retile_active_workspace(self);
            self.reconcile_snap_assist_candidates();
            self.request_all_output_frames();
        }
        self.persist_workspace_wallpaper_preferences();
    }

    /// Returns tiling preferences through the stable workspace identity.
    pub fn workspace_tiling_config_by_id(
        &self,
        workspace_id: u64,
    ) -> Option<crate::tiling::TilingConfig> {
        let index = self.workspace_index_by_id(workspace_id)?;
        self.workspace_tiling_config(index)
    }

    /// Updates tiling preferences through the stable workspace identity.
    pub fn set_workspace_tiling_config_by_id(
        &mut self,
        workspace_id: u64,
        config: crate::tiling::TilingConfig,
    ) -> bool {
        let Some(index) = self.workspace_index_by_id(workspace_id) else {
            return false;
        };
        self.set_workspace_tiling_config(index, config)
    }

    /// Resolves a stable workspace identity to its aligned compositor-state slot.
    /// Returns None if the registry and per-workspace state have diverged.
    pub fn workspace_index_by_id(&self, workspace_id: u64) -> Option<usize> {
        if workspace_id == 0
            || self.windowing.workspace_state_ids.len() != self.windowing.window_manager.workspace_count()
            || self.windowing.desktop_items.len() != self.windowing.workspace_state_ids.len()
            || self.windowing.desktop_selections.len() != self.windowing.workspace_state_ids.len()
        {
            return None;
        }
        let index = self
            .workspace_state_ids
            .iter()
            .position(|id| *id == workspace_id)?;
        (self.windowing.window_manager.workspace_id_at(index)?.get() == workspace_id).then_some(index)
    }

    /// Returns the stable identity associated with a compositor-state slot.
    pub fn workspace_state_id_at(&self, index: usize) -> Option<u64> {
        self.workspace_index_by_id(*self.windowing.workspace_state_ids.get(index)?)
            .map(|_| self.windowing.workspace_state_ids[index])
    }

    /// Returns the tiling preferences for a workspace.
    ///
    /// Invalid workspace indices return None.
    pub fn workspace_tiling_config(&self, workspace: usize) -> Option<crate::tiling::TilingConfig> {
        self.windowing.tiling_configs.get(workspace).copied()
    }

    /// Sets the tiling preferences for one workspace and reapplies its layout
    /// immediately when that workspace is active.
    pub fn set_workspace_tiling_config(
        &mut self,
        workspace: usize,
        config: crate::tiling::TilingConfig,
    ) -> bool {
        let Some(current) = self.windowing.tiling_configs.get_mut(workspace) else {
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
        self.windowing.tiling_settings.set_workspace(workspace, shared);
        self.windowing.tiling_settings_revision = self.windowing.tiling_settings.revision();
        self.persist_workspace_wallpaper_preferences();
        if workspace == self.windowing.window_manager.active_workspace() {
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
        if !self.windowing.window_manager.swap_tiling_order(first, second) {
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
        let id = self.windowing.window_manager.create_tab_group(first, second)?;
        super::tiling::retile_active_workspace(self);
        self.reconcile_snap_assist_candidates();
        self.request_all_output_frames();
        Some(id)
    }

    /// Adds an ungrouped tiled window to an existing active-workspace group.
    pub fn add_window_to_tiling_tab_group(&mut self, group_id: u64, surface: &WlSurface) -> bool {
        if !self.windowing.window_manager.add_to_tab_group(group_id, surface) {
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
        self.windowing.window_manager.raise_toplevel(surface);
        self.reconcile_snap_assist_candidates();
        self.focus_surface(Some(surface.clone()));
        self.refresh_pointer_focus_at_current_location();
        self.request_all_output_frames();
        true
    }

    /// Removes a window from its tab group, dissolving groups with one member.
    pub fn detach_window_from_tiling_tab_group(&mut self, surface: &WlSurface) -> bool {
        if self.windowing.window_manager.detach_from_tab_group(surface).is_none() {
            return false;
        }
        self.reconcile_snap_assist_candidates();
        super::tiling::retile_active_workspace(self);
        self.request_all_output_frames();
        true
    }

    /// Returns tab-group snapshots for the active workspace.
    pub fn active_tiling_tab_groups(&self) -> Vec<crate::window_manager::TilingTabGroup> {
        self.windowing.window_manager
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
        self.persist_workspace_wallpaper_preferences();
        self.request_all_output_frames();
        true
    }

    /// Requests a bounded logical size for a managed toplevel.
    ///
    /// The new dimensions are sent to the client through the XDG configure
    /// handshake. Returns false when the surface is not managed.
    pub fn resize_toplevel(&mut self, surface: &WlSurface, size: (i32, i32)) -> bool {
        let resized = self.windowing.window_manager.resize_toplevel(surface, size);
        if resized {
            self.synchronize_native_window_geometry(surface);
            self.reconcile_snap_assist_candidates();
        }
        resized
    }

    /// Moves a managed toplevel surface to a workspace by its zero-based index.
    ///
    /// Returns `false` when the surface is unmanaged or the workspace index
    /// is invalid. Focus is refreshed after a successful move.
    pub fn move_toplevel_to_workspace(&mut self, surface: &WlSurface, workspace: usize) -> bool {
        let Some(target_workspace_id) = self
            .windowing
            .window_manager
            .workspace_id_at(workspace)
            .and_then(|id| aurea_windowing::WorkspaceId::new(id.get()))
        else {
            return false;
        };
        let Some(window_id) = self.window_protocols.id_for_surface(surface) else {
            return false;
        };
        if self.windowing.native.workspaces().index_of(target_workspace_id).is_none() {
            return false;
        }
        if !self
            .window_manager
            .move_toplevel_to_workspace(surface, workspace)
        {
            return false;
        }
        if self.windowing.native.window(window_id).is_some()
            && let Err(error) = self.windowing.native.move_to_workspace(window_id, target_workspace_id)
        {
            tracing::warn!(
                window_id = window_id.get(),
                workspace_id = target_workspace_id.get(),
                ?error,
                "Native windowing rejected a workspace move accepted by the protocol adapter"
            );
        }

        // Moving a proposed window away from the active workspace invalidates
        // its Snap Assist candidate; reconcile before the next scene is drawn.
        self.reconcile_snap_assist_candidates();
        self.focus_surface(self.windowing.window_manager.active_workspace_surface());
        self.refresh_pointer_focus_at_current_location();
        self.request_all_output_frames();

        true
    }
}
