// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! workspace operations for the compositor window manager.

use super::*;

impl WindowManager {
    pub fn active_workspace(&self) -> usize {
        self.active_workspace
    }

    /// Returns the stable identity for a workspace in display order.
    pub fn workspace_id_at(&self, index: usize) -> Option<WorkspaceId> {
        self.workspace_registry.id_at(index)
    }

    /// Returns the stable identity of the active workspace.
    pub fn active_workspace_id(&self) -> WorkspaceId {
        self.workspace_registry.active()
    }

    /// Switches to a workspace by its zero-based index.
    ///
    /// Returns `false` when the index is outside the configured workspace set.
    pub fn switch_workspace(&mut self, workspace: usize) -> bool {
        let Some(id) = self.workspace_registry.id_at(workspace) else {
            return false;
        };
        if !self.workspace_registry.switch_to(id) {
            return false;
        }

        self.active_workspace = workspace;
        true
    }

    /// Moves a managed toplevel to a workspace by its zero-based index.
    ///
    /// Returns `false` when either the surface is unmanaged or the workspace
    /// index is outside the configured workspace set.
    pub fn move_toplevel_to_workspace(&mut self, surface: &WlSurface, workspace: usize) -> bool {
        if workspace >= Self::WORKSPACE_COUNT {
            return false;
        }

        self.remove_dead_toplevels();
        self.detach_from_snap_group(surface);

        // Moving one tab must not dissolve the other members' group.
        if let Some(group_index) = self
            .tab_groups
            .iter()
            .position(|group| group.members.iter().any(|member| member == surface))
        {
            let group = &mut self.tab_groups[group_index];
            group.members.retain(|member| member != surface);
            if &group.active == surface
                && let Some(next) = group.members.first()
            {
                group.active = (*next).clone();
            }
            if group.members.len() < 2 {
                self.tab_groups.remove(group_index);
            }
        }

        let Some(toplevel) = self
            .toplevels
            .iter_mut()
            .find(|toplevel| toplevel.surface.wl_surface() == surface)
        else {
            return false;
        };

        toplevel.workspace = workspace;
        true
    }
}
