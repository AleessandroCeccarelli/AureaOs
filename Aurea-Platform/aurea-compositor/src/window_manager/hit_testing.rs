// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pointer hit testing for tab strips and window caption controls.

use super::*;

impl WindowManager {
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

        /// Resolves a primary click in the shared left-aligned caption controls.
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
                let local_x = point.x - f64::from(window.location.x);
                let local_y = point.y - f64::from(window.location.y);
                let Some(action) = aurea_desktop_api::window_chrome::caption_action_at(
                    local_x,
                    local_y,
                    f64::from(geometry.size.w),
                    f64::from(geometry.size.h),
                ) else {
                    continue;
                };
                return Some((window.surface.wl_surface().clone(), action));
            }
            None
        }

        /// Resolves a click in the draggable portion of a window caption, after the left controls.
        /// The leftmost 138 logical pixels are reserved for caption controls.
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
                let local_x = point.x - left;
                let local_y = point.y - top;
                if aurea_desktop_api::window_chrome::caption_drag_region_contains(
                    local_x,
                    local_y,
                    f64::from(geometry.size.w),
                    f64::from(geometry.size.h),
                ) {
                    return Some(window.surface.wl_surface().clone());
                }
            }
            None
        }
}
