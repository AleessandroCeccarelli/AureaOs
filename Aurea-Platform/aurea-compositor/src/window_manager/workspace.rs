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

    /// Returns the current number of registered virtual workspaces.
    pub fn workspace_count(&self) -> usize {
        self.workspace_registry.len()
    }

    /// Returns the stable identity for a workspace in display order.
    pub fn workspace_id_at(&self, index: usize) -> Option<WorkspaceId> {
        self.workspace_registry.id_at(index)
    }

    /// Returns stable workspace identities in their visible order.
    pub fn workspace_ids(&self) -> Vec<u64> {
        self.workspace_registry.ordered_ids()
    }

    pub fn next_workspace_id(&self) -> u64 {
        self.workspace_registry.next_id()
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

    /// Replaces generated startup identities with a validated persisted ordering.
    /// This is restricted to an empty manager before clients are admitted.
    pub fn restore_workspace_registry(&mut self, registry: WorkspaceRegistry) -> bool {
        if !self.toplevels.is_empty()
            || !self.tab_groups.is_empty()
            || !self.snap_groups.is_empty()
            || registry.is_empty()
        {
            return false;
        }
        let Some(active_index) = registry.index_of(registry.active()) else {
            return false;
        };
        self.active_workspace = active_index;
        self.workspace_registry = registry;
        true
    }

    /// Creates a workspace and activates it, retaining legacy zero-based indices.
    pub fn create_workspace(&mut self) -> Option<usize> {
        let id = self.workspace_registry.create()?;
        let index = self.workspace_registry.index_of(id)?;
        self.active_workspace = index;
        Some(index)
    }

    /// Removes a workspace and migrates its windows and groups before returning.
    /// Windows on the removed workspace move to the active replacement workspace.
    pub fn remove_workspace(&mut self, workspace: usize) -> Option<usize> {
        let removed_id = self.workspace_registry.id_at(workspace)?;
        let current_active_id = self.workspace_registry.active();
        let removed = self.workspace_registry.remove(removed_id)?;
        let replacement_index = self
            .workspace_registry
            .index_of(removed.replacement_active)?;
        let replacement_id = removed.replacement_active;

        for window in &mut self.toplevels {
            if window.workspace == workspace {
                window.workspace = replacement_index;
                window.workspace_id = replacement_id;
            } else if window.workspace > workspace {
                window.workspace -= 1;
            }
        }
        for group in &mut self.tab_groups {
            if group.workspace == workspace {
                group.workspace = replacement_index;
                group.workspace_id = replacement_id;
            } else if group.workspace > workspace {
                group.workspace -= 1;
            }
        }
        for group in &mut self.snap_groups {
            if group.workspace == workspace {
                group.workspace = replacement_index;
                group.workspace_id = replacement_id;
            } else if group.workspace > workspace {
                group.workspace -= 1;
            }
        }

        self.active_workspace = self
            .workspace_registry
            .index_of(current_active_id)
            .unwrap_or(replacement_index);
        Some(self.active_workspace)
    }

    /// Moves a managed toplevel to a workspace by its zero-based index.
    ///
    /// Returns `false` when either the surface is unmanaged or the workspace
    /// index is outside the configured workspace set.
    pub fn move_toplevel_to_workspace(&mut self, surface: &WlSurface, workspace: usize) -> bool {
        if workspace >= self.workspace_registry.len() {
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

        let Some(workspace_id) = self.workspace_registry.id_at(workspace) else {
            return false;
        };
        let Some(toplevel) = self
            .toplevels
            .iter_mut()
            .find(|toplevel| toplevel.surface.wl_surface() == surface)
        else {
            return false;
        };

        toplevel.workspace = workspace;
        toplevel.workspace_id = workspace_id;
        true
    }
}
