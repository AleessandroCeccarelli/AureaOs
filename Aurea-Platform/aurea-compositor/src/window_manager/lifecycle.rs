// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! lifecycle operations for the compositor window manager.

use super::*;

impl WindowManager {
    /// Returns protocol surfaces whose XDG toplevel role has been destroyed.
    /// The caller must release their native identity before pruning the handles.
    pub(crate) fn dead_toplevel_surfaces(&self) -> Vec<WlSurface> {
        self.toplevels
            .iter()
            .filter(|toplevel| !toplevel.surface.alive())
            .map(|toplevel| toplevel.surface.wl_surface().clone())
            .collect()
    }

    /// Requests the standard XDG close event for a managed toplevel.
    pub fn close_toplevel(&self, surface: &WlSurface) -> bool {
        let Some(window) = self
            .toplevels
            .iter()
            .find(|window| window.surface.alive() && window.surface.wl_surface() == surface)
        else {
            return false;
        };
        window.surface.send_close();
        true
    }

    pub fn remove_dead_toplevels(&mut self) -> bool {
        let previous_toplevel_count = self.toplevels.len();
        self.toplevels.retain(|toplevel| toplevel.surface.alive());

        let live: Vec<WlSurface> = self
            .toplevels
            .iter()
            .filter(|window| window.mapped)
            .map(|window| window.surface.wl_surface().clone())
            .collect();
        let visible: Vec<WlSurface> = self
            .toplevels
            .iter()
            .filter(|window| window.mapped && !window.minimized)
            .map(|window| window.surface.wl_surface().clone())
            .collect();

        let mut changed = self.toplevels.len() != previous_toplevel_count;
        changed |= self.prune_window_transitions();
        let previous_snap_group_count = self.snap_groups.len();
        let previous_snap_member_count: usize = self
            .snap_groups
            .iter()
            .map(|group| group.members.len())
            .sum();
        self.snap_groups.retain_mut(|group| {
            group.members.retain(|(member, _)| {
                self.toplevels.iter().any(|window| {
                    window.surface.alive() && window.mapped && window.surface.wl_surface() == member
                })
            });
            group.members.len() >= 2
        });
        let current_snap_member_count: usize = self
            .snap_groups
            .iter()
            .map(|group| group.members.len())
            .sum();
        changed |= self.snap_groups.len() != previous_snap_group_count
            || current_snap_member_count != previous_snap_member_count;
        self.tab_groups.retain_mut(|group| {
            let previous_member_count = group.members.len();
            let previous_active = group.active.clone();

            group
                .members
                .retain(|member| live.iter().any(|surface| surface == member));
            if !group.members.iter().any(|member| member == &group.active)
                && let Some(next) = group
                    .members
                    .iter()
                    .find(|member| visible.iter().any(|surface| surface == *member))
                    .or_else(|| group.members.first())
            {
                group.active = next.clone();
            }

            changed |=
                group.members.len() != previous_member_count || group.active != previous_active;
            group.members.len() >= 2
        });

        changed
    }
}
