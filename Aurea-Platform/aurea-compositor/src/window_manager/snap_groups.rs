// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Recoverable multi-window Snap arrangements, separate from tabbed stacks.

use super::*;

impl WindowManager {
    /// Registers a completed Snap arrangement after all placements have been
    /// explicitly committed. Every member must still be a mapped window in
    /// the active workspace and may belong to only one recoverable group.
    pub fn create_snap_group(
        &mut self,
        output: TileRect,
        members: Vec<(WlSurface, TileRect)>,
    ) -> Option<u64> {
        self.remove_dead_toplevels();
        if members.len() < 2 || output.width <= 0 || output.height <= 0 {
            return None;
        }

        let mut unique = std::collections::HashSet::new();
        for (surface, bounds) in &members {
            if !unique.insert(surface.clone())
                || bounds.width <= 0
                || bounds.height <= 0
                || !self.toplevels.iter().any(|window| {
                    window.surface.alive()
                        && window.mapped
                        && !window.minimized
                        && window.workspace_id == self.workspace_registry.active()
                        && window.surface.wl_surface() == surface
                })
                || self
                    .snap_groups
                    .iter()
                    .any(|group| group.members.iter().any(|(member, _)| member == surface))
            {
                return None;
            }
        }

        let id = self.next_snap_group_id;
        self.next_snap_group_id = self.next_snap_group_id.saturating_add(1);
        self.snap_groups.push(SnapGroup {
            id,
            workspace_id: self.workspace_registry.active(),
            workspace: self.active_workspace,
            output,
            members,
        });
        Some(id)
    }

    /// Returns recoverable Snap arrangements belonging to the active workspace.
    pub fn active_snap_groups(&self) -> impl Iterator<Item = &SnapGroup> {
        self.snap_groups
            .iter()
            .filter(|group| group.workspace_id == self.workspace_registry.active())
    }

    /// Returns the active-workspace Snap group containing a surface.
    pub fn snap_group_for_surface(&self, surface: &WlSurface) -> Option<u64> {
        self.active_snap_groups()
            .find(|group| group.members.iter().any(|(member, _)| member == surface))
            .map(|group| group.id)
    }

    /// Removes one member from its Snap arrangement. The remaining windows
    /// keep their current placements; groups dissolve when fewer than two
    /// members remain.
    pub fn detach_from_snap_group(&mut self, surface: &WlSurface) -> bool {
        let Some(index) = self
            .snap_groups
            .iter()
            .position(|group| group.members.iter().any(|(member, _)| member == surface))
        else {
            return false;
        };
        let group = &mut self.snap_groups[index];
        group.members.retain(|(member, _)| member != surface);
        if group.members.len() < 2 {
            self.snap_groups.remove(index);
        }
        true
    }

    /// Dissolves the group record while preserving every member's current
    /// geometry and floating/tiling state.
    pub fn dissolve_snap_group(&mut self, id: u64) -> bool {
        let Some(index) = self.snap_groups.iter().position(|group| group.id == id) else {
            return false;
        };
        self.snap_groups.remove(index);
        true
    }

    /// Restores every member of a recoverable Snap group to its saved
    /// destination. The operation is accepted only in the group's workspace
    /// and only while every member remains mapped and alive.
    pub fn restore_snap_group(&mut self, id: u64) -> bool {
        self.remove_dead_toplevels();
        let Some(group) = self
            .snap_groups
            .iter()
            .find(|group| group.id == id)
            .cloned()
        else {
            return false;
        };
        if group.workspace_id != self.workspace_registry.active()
            || group.members.len() < 2
            || group.members.iter().any(|(surface, bounds)| {
                bounds.width <= 0
                    || bounds.height <= 0
                    || !self.toplevels.iter().any(|window| {
                        window.surface.alive()
                            && window.mapped
                            && window.workspace_id == group.workspace_id
                            && window.surface.wl_surface() == surface
                    })
            })
        {
            return false;
        }

        for (surface, bounds) in &group.members {
            if !self.set_toplevel_floating(surface, false)
                || !self.set_toplevel_geometry(
                    surface,
                    (bounds.x, bounds.y),
                    (bounds.width, bounds.height),
                )
            {
                return false;
            }
        }
        true
    }

    /// Refreshes the saved destination after a member is explicitly resized
    /// or moved by a compositor-owned placement operation.
    pub fn update_snap_group_member(&mut self, surface: &WlSurface, bounds: TileRect) -> bool {
        if bounds.width <= 0 || bounds.height <= 0 {
            return false;
        }
        let Some((_, saved_bounds)) = self.snap_groups.iter_mut().find_map(|group| {
            group
                .members
                .iter_mut()
                .find(|(member, _)| member == surface)
        }) else {
            return false;
        };
        *saved_bounds = bounds;
        true
    }
}
