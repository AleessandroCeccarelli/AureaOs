// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Read-only tab-group queries and presentation snapshots.

use super::*;

type TabGroupLayout = (
    u64,
    Point<i32, smithay::utils::Logical>,
    Size<i32, smithay::utils::Logical>,
    usize,
    usize,
);

impl WindowManager {
        /// Returns tab groups belonging to the active workspace.
        pub fn active_workspace_tab_groups(&self) -> impl Iterator<Item = &TilingTabGroup> {
            self.tab_groups
                .iter()
                .filter(|group| group.workspace == self.active_workspace)
        }

        /// Returns the logical tile bounds and active tab index for each visible group.
        pub(crate) fn active_tab_group_layouts(&self) -> Vec<TabGroupLayout> {
            self.active_workspace_tab_groups()
                .filter_map(|group| {
                    let active_index = group
                        .members
                        .iter()
                        .position(|member| member == &group.active)?;
                    let window = self.toplevels.iter().find(|window| {
                        window.mapped
                            && !window.minimized
                            && window.surface.alive()
                            && window.surface.wl_surface() == &group.active
                    })?;
                    let geometry = Window::new_wayland_window(window.surface.clone()).geometry();
                    (geometry.size.w > 0 && geometry.size.h > 0).then_some((
                        group.id,
                        window.location,
                        geometry.size,
                        group.members.len(),
                        active_index,
                    ))
                })
                .collect()
        }

        /// Finds the active-workspace group containing a surface.
        pub fn tab_group_for_surface(&self, surface: &WlSurface) -> Option<&TilingTabGroup> {
            self.tab_groups.iter().find(|group| {
                group.workspace == self.active_workspace
                    && group.members.iter().any(|member| member == surface)
            })
        }
}
