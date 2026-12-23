// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! tab groups operations for the compositor window manager.

use super::*;

mod hit_testing;
mod queries;

impl WindowManager {
    pub fn create_tab_group(&mut self, first: &WlSurface, second: &WlSurface) -> Option<u64> {
        if first == second {
            return None;
        }
        self.remove_dead_toplevels();
        let eligible = |surface: &WlSurface| {
            self.toplevels.iter().any(|window| {
                window.surface.alive()
                    && window.mapped
                    && window.workspace_id == self.workspace_registry.active()
                    && !window.floating
                    && !window.minimized
                    && window.surface.wl_surface() == surface
            })
        };
        if !eligible(first)
            || !eligible(second)
            || self.tab_groups.iter().any(|group| {
                group
                    .members
                    .iter()
                    .any(|member| member == first || member == second)
            })
        {
            return None;
        }
        let id = self.next_tab_group_id;
        self.next_tab_group_id = self.next_tab_group_id.saturating_add(1);
        self.tab_groups.push(TilingTabGroup {
            id,
            workspace_id: self.workspace_registry.active(),
            workspace: self.active_workspace,
            members: vec![first.clone(), second.clone()],
            active: first.clone(),
        });
        Some(id)
    }

    /// Adds an ungrouped mapped window and makes it the active tab.
    pub fn add_to_tab_group(&mut self, group_id: u64, surface: &WlSurface) -> bool {
        self.remove_dead_toplevels();
        let eligible = self.toplevels.iter().any(|window| {
            window.surface.alive()
                && window.mapped
                && window.workspace_id == self.workspace_registry.active()
                && !window.floating
                && !window.minimized
                && window.surface.wl_surface() == surface
        });
        if !eligible
            || self
                .tab_groups
                .iter()
                .any(|group| group.members.iter().any(|member| member == surface))
        {
            return false;
        }
        let Some(group) = self
            .tab_groups
            .iter_mut()
            .find(|group| group.id == group_id && group.workspace_id == self.workspace_registry.active())
        else {
            return false;
        };
        group.members.push(surface.clone());
        group.active = surface.clone();
        true
    }

    /// Selects the visible member of a tab group.
    pub fn activate_tab_group_member(&mut self, group_id: u64, surface: &WlSurface) -> bool {
        let Some(group) = self.tab_groups.iter_mut().find(|group| {
            group.id == group_id
                && group.workspace_id == self.workspace_registry.active()
                && group.members.iter().any(|member| member == surface)
        }) else {
            return false;
        };
        group.active = surface.clone();
        true
    }

    /// Detaches a member; a group with fewer than two members is dissolved.
    pub fn detach_from_tab_group(&mut self, surface: &WlSurface) -> Option<u64> {
        let index = self.tab_groups.iter().position(|group| {
            group.workspace_id == self.workspace_registry.active()
                && group.members.iter().any(|member| member == surface)
        })?;
        let group = &mut self.tab_groups[index];
        group.members.retain(|member| member != surface);
        if group.members.is_empty() {
            return Some(self.tab_groups.remove(index).id);
        }
        if &group.active == surface {
            group.active = group.members[0].clone();
        }
        let id = group.id;
        if group.members.len() < 2 {
            self.tab_groups.remove(index);
        }
        Some(id)
    }
}
