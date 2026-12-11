// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! lifecycle operations for the compositor window manager.

use super::*;

impl WindowManager {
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
        self.tab_groups.retain_mut(|group| {
            let previous_member_count = group.members.len();
            let previous_active = group.active.clone();

            group
                .members
                .retain(|member| live.iter().any(|surface| surface == member));
            if !group.members.iter().any(|member| member == &group.active) {
                if let Some(next) = group
                    .members
                    .iter()
                    .find(|member| visible.iter().any(|surface| surface == *member))
                    .or_else(|| group.members.first())
                {
                    group.active = next.clone();
                }
            }

            changed |=
                group.members.len() != previous_member_count || group.active != previous_active;
            group.members.len() >= 2
        });

        changed
    }

    /// Returns the number of currently alive toplevels.
}
