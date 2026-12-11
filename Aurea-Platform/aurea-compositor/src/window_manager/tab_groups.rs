// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! tab groups operations for the compositor window manager.

use super::*;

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
                    && window.workspace == self.active_workspace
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
                && window.workspace == self.active_workspace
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
            .find(|group| group.id == group_id && group.workspace == self.active_workspace)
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
                && group.workspace == self.active_workspace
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
            group.workspace == self.active_workspace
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

    /// Returns tab groups belonging to the active workspace.
    pub fn active_workspace_tab_groups(&self) -> impl Iterator<Item = &TilingTabGroup> {
        self.tab_groups
            .iter()
            .filter(|group| group.workspace == self.active_workspace)
    }

    /// Returns the logical tile bounds and active tab index for each visible group.
    pub(crate) fn active_tab_group_layouts(
        &self,
    ) -> Vec<(
        u64,
        Point<i32, smithay::utils::Logical>,
        Size<i32, smithay::utils::Logical>,
        usize,
        usize,
    )> {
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

    /// Resolves a pointer position inside a tab strip to its tab member.
    pub(crate) fn tab_at_location(
        &self,
        point: Point<f64, smithay::utils::Logical>,
    ) -> Option<(u64, WlSurface)> {
        self.active_workspace_tab_groups()
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .find_map(|group| {
                let window = self.toplevels.iter().find(|window| {
                    window.mapped
                        && window.surface.alive()
                        && window.surface.wl_surface() == &group.active
                })?;
                let geometry = Window::new_wayland_window(window.surface.clone()).geometry();
                let strip_bottom = f64::from(window.location.y.saturating_add(30));
                let left = f64::from(window.location.x);
                let right = left + f64::from(geometry.size.w);
                if point.x < left
                    || point.x >= right
                    || point.y < f64::from(window.location.y)
                    || point.y >= strip_bottom
                {
                    return None;
                }
                let relative = (point.x - left) / f64::from(geometry.size.w.max(1));
                let index = ((relative * group.members.len() as f64).floor() as usize)
                    .min(group.members.len().saturating_sub(1));
                Some((group.id, group.members[index].clone()))
            })
    }

    /// Resolves a primary click in the top-right caption controls.
    pub(crate) fn caption_action_at(
        &self,
        point: Point<f64, smithay::utils::Logical>,
    ) -> Option<(WlSurface, CaptionAction)> {
        for window in self.toplevels.iter().rev().filter(|window| {
            window.surface.alive()
                && window.mapped
                && !window.minimized
                && window.workspace == self.active_workspace
                && self.is_active_tab_member(window.surface.wl_surface())
        }) {
            let geometry = Window::new_wayland_window(window.surface.clone()).geometry();
            let left = f64::from(window.location.x);
            let top = f64::from(window.location.y);
            let right = left + f64::from(geometry.size.w);
            if point.x < right - 138.0 || point.x >= right || point.y < top || point.y >= top + 36.0
            {
                continue;
            }
            let offset = right - point.x;
            let action = if offset <= 46.0 {
                CaptionAction::Close
            } else if offset <= 92.0 {
                CaptionAction::ToggleMaximize
            } else {
                CaptionAction::Minimize
            };
            return Some((window.surface.wl_surface().clone(), action));
        }
        None
    }

    /// Resolves a click in the draggable portion of a window caption.
    /// The rightmost 138 logical pixels are reserved for caption controls.
    pub(crate) fn caption_drag_surface_at(
        &self,
        point: Point<f64, smithay::utils::Logical>,
    ) -> Option<WlSurface> {
        for window in self.toplevels.iter().rev().filter(|window| {
            window.surface.alive()
                && window.mapped
                && !window.minimized
                && window.workspace == self.active_workspace
                && self.is_active_tab_member(window.surface.wl_surface())
        }) {
            let geometry = Window::new_wayland_window(window.surface.clone()).geometry();
            let left = f64::from(window.location.x);
            let top = f64::from(window.location.y);
            let right = left + f64::from(geometry.size.w);
            if point.x >= left && point.x < right - 138.0 && point.y >= top && point.y < top + 36.0
            {
                return Some(window.surface.wl_surface().clone());
            }
        }
        None
    }

    /// Sets whether a managed window is detached from the workspace tiling tree.
}
