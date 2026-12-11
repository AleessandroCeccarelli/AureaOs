// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Top-level window management.

use crate::tiling::TileRect;

use smithay::{
    desktop::Window,
    reexports::wayland_server::protocol::wl_surface::WlSurface,
    utils::{Point, Size},
    wayland::shell::xdg::ToplevelSurface,
};

/// Action represented by a shared window caption control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CaptionAction {
    Minimize,
    ToggleMaximize,
    Close,
}

/// Manages the lifecycle and stacking order of XDG toplevel windows.
#[derive(Default)]
pub struct WindowManager {
    /// Bottom-to-top stacking order; the final entry is visually topmost.
    toplevels: Vec<ManagedToplevel>,
    active_workspace: usize,
    /// Stable ordering used by the tiling tree, independent of visual stacking.
    next_tiling_order: u64,
    /// Compositor-owned tab groups, scoped to their creating workspace.
    tab_groups: Vec<TilingTabGroup>,
    next_tab_group_id: u64,
}

/// A tabbed stack occupying one logical tile.
#[derive(Clone)]
pub struct TilingTabGroup {
    pub id: u64,
    pub workspace: usize,
    members: Vec<WlSurface>,
    active: WlSurface,
}

impl TilingTabGroup {
    pub fn members(&self) -> &[WlSurface] {
        &self.members
    }
    pub fn active(&self) -> &WlSurface {
        &self.active
    }
    pub fn member_count(&self) -> usize {
        self.members.len()
    }
}

struct ManagedToplevel {
    surface: ToplevelSurface,
    mapped: bool,
    location: Point<i32, smithay::utils::Logical>,
    workspace: usize,
    tiling_order: u64,
    /// User-detached windows are excluded from automatic tiling until reattached.
    floating: bool,
    minimized: bool,
    restore_geometry: Option<(
        Point<i32, smithay::utils::Logical>,
        Size<i32, smithay::utils::Logical>,
    )>,
}

impl WindowManager {
    /// Number of virtual workspaces provided by the initial desktop model.
    pub const WORKSPACE_COUNT: usize = 4;
    pub const MIN_WINDOW_WIDTH: i32 = 320;
    pub const MIN_WINDOW_HEIGHT: i32 = 240;
    pub const MAX_WINDOW_WIDTH: i32 = 3840;
    pub const MAX_WINDOW_HEIGHT: i32 = 2160;

    /// Creates an empty window manager.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a new toplevel and sends its initial configure.
    pub fn add_toplevel(&mut self, surface: ToplevelSurface) {
        self.remove_dead_toplevels();
        surface.send_configure();

        let tiling_order = self.next_tiling_order;
        self.next_tiling_order = self.next_tiling_order.saturating_add(1);
        self.toplevels.push(ManagedToplevel {
            surface,
            mapped: false,
            location: Point::from((0, 0)),
            workspace: self.active_workspace,
            tiling_order,
            floating: false,
            minimized: false,
            restore_geometry: None,
        });
    }

    /// Returns the zero-based index of the active workspace.
    pub fn active_workspace(&self) -> usize {
        self.active_workspace
    }

    /// Switches to a workspace by its zero-based index.
    ///
    /// Returns `false` when the index is outside the configured workspace set.
    pub fn switch_workspace(&mut self, workspace: usize) -> bool {
        if workspace >= Self::WORKSPACE_COUNT {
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

        // Moving one tab must not dissolve the other members' group.
        if let Some(group_index) = self
            .tab_groups
            .iter()
            .position(|group| group.members.iter().any(|member| member == surface))
        {
            let group = &mut self.tab_groups[group_index];
            group.members.retain(|member| member != surface);
            if &group.active == surface {
                if let Some(next) = group.members.first() {
                    group.active = (*next).clone();
                }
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

    /// Creates a group from two mapped, tiled windows on the active workspace.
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
    pub fn set_toplevel_floating(&mut self, surface: &WlSurface, floating: bool) -> bool {
        let Some(index) = self
            .toplevels
            .iter()
            .position(|window| window.surface.wl_surface() == surface && window.surface.alive())
        else {
            return false;
        };

        // Pointer motion can request the same floating state on every sample.
        // Keep this transition idempotent and avoid repeatedly touching tab
        // group membership after the first detach.
        if self.toplevels[index].floating == floating {
            return true;
        }

        // Detaching a tab from tiling must also detach it from its tab group.
        // Otherwise the remaining group can retain an active member that is
        // excluded from the tile list, making the entire group disappear.
        if floating {
            self.detach_from_tab_group(surface);
        }

        self.toplevels[index].floating = floating;
        true
    }

    /// Reports whether a managed window is currently detached from tiling.
    pub fn is_toplevel_floating(&self, surface: &WlSurface) -> Option<bool> {
        self.toplevels
            .iter()
            .find(|window| window.surface.wl_surface() == surface && window.surface.alive())
            .map(|window| window.floating)
    }

    /// Hides a mapped window without destroying its Wayland surface.
    pub fn minimize_toplevel(&mut self, surface: &WlSurface) -> bool {
        let Some(window) = self.toplevels.iter_mut().find(|window| {
            window.surface.alive()
                && window.mapped
                && window.workspace == self.active_workspace
                && window.surface.wl_surface() == surface
        }) else {
            return false;
        };
        // A repeated Dock/window-manager request must not replay the minimize
        // transition or trigger another workspace retile and focus handoff.
        if window.minimized {
            return false;
        }
        window.minimized = true;

        // If the minimized surface was the visible tab, promote the first
        // mapped, non-minimized member so the group keeps its tile.
        if let Some(group) = self.tab_groups.iter_mut().find(|group| {
            group.workspace == self.active_workspace
                && &group.active == surface
                && group.members.iter().any(|member| member == surface)
        }) {
            if let Some(next) = group.members.iter().find(|member| {
                *member != surface
                    && self.toplevels.iter().any(|candidate| {
                        candidate.surface.alive()
                            && candidate.mapped
                            && !candidate.minimized
                            && candidate.workspace == group.workspace
                            && candidate.surface.wl_surface() == *member
                    })
            }) {
                group.active = next.clone();
            }
        }
        true
    }

    /// Restores a minimized window to the active scene.
    pub fn restore_minimized_toplevel(&mut self, surface: &WlSurface) -> bool {
        let Some(window) = self.toplevels.iter_mut().find(|window| {
            window.surface.alive() && window.mapped && window.surface.wl_surface() == surface
        }) else {
            return false;
        };
        if !window.minimized {
            return false;
        }
        window.minimized = false;

        // If every other tab was minimized, the group can still point at a
        // hidden member. Make the restored surface visible again in that case;
        // otherwise preserve the user's currently selected tab.
        if let Some(group) = self.tab_groups.iter_mut().find(|group| {
            group.workspace == self.active_workspace
                && group.members.iter().any(|member| member == surface)
        }) {
            let active_is_visible = self.toplevels.iter().any(|candidate| {
                candidate.surface.alive()
                    && candidate.mapped
                    && !candidate.minimized
                    && candidate.workspace == group.workspace
                    && candidate.surface.wl_surface() == &group.active
            });
            if !active_is_visible {
                group.active = surface.clone();
            }
        }
        true
    }

    /// Returns minimized windows belonging to the active workspace.
    ///
    /// The Dock consumes this stable snapshot to keep minimized applications
    /// represented without exposing mutable compositor-owned window records.
    pub fn minimized_toplevels(&self) -> Vec<WlSurface> {
        self.toplevels
            .iter()
            .filter(|window| {
                window.surface.alive()
                    && window.mapped
                    && window.workspace == self.active_workspace
                    && window.minimized
            })
            .map(|window| window.surface.wl_surface().clone())
            .collect()
    }

    /// Returns all minimized windows across workspaces for the global Dock.
    pub fn all_minimized_toplevels(&self) -> Vec<(usize, WlSurface)> {
        self.toplevels
            .iter()
            .filter(|window| window.surface.alive() && window.mapped && window.minimized)
            .map(|window| (window.workspace, window.surface.wl_surface().clone()))
            .collect()
    }

    /// Reports whether a managed window is minimized.
    pub fn is_toplevel_minimized(&self, surface: &WlSurface) -> bool {
        self.toplevels.iter().any(|window| {
            window.surface.alive() && window.surface.wl_surface() == surface && window.minimized
        })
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

    /// Maximizes a window inside its output work area and remembers its geometry.
    pub fn maximize_toplevel(&mut self, surface: &WlSurface, work_area: TileRect) -> bool {
        let Some(window) = self.toplevels.iter_mut().find(|window| {
            window.surface.alive()
                && window.mapped
                && !window.minimized
                && window.workspace == self.active_workspace
                && window.surface.wl_surface() == surface
        }) else {
            return false;
        };
        // Do not resend maximize configures when the window is already
        // maximized; its saved geometry is the authoritative restore state.
        if window.restore_geometry.is_some() {
            return false;
        }
        {
            let geometry = Window::new_wayland_window(window.surface.clone()).geometry();
            window.restore_geometry = Some((window.location, geometry.size));
        }
        let width = work_area.width.max(Self::MIN_WINDOW_WIDTH);
        let height = work_area.height.max(Self::MIN_WINDOW_HEIGHT);
        window.location = Point::from((work_area.x, work_area.y));
        window.surface.with_pending_state(|state| {
            state.size = Some(Size::from((width, height)));
            state.states.set(smithay::reexports::wayland_protocols::xdg::shell::server::xdg_toplevel::State::Maximized);
        });
        window.surface.send_configure();
        true
    }

    /// Restores a maximized window to the geometry saved before maximization.
    pub fn restore_maximized_toplevel(&mut self, surface: &WlSurface) -> bool {
        let Some(window) = self.toplevels.iter_mut().find(|window| {
            window.surface.alive()
                && window.mapped
                && !window.minimized
                && window.workspace == self.active_workspace
                && window.surface.wl_surface() == surface
        }) else {
            return false;
        };
        let Some((location, size)) = window.restore_geometry.take() else {
            return false;
        };
        window.location = location;
        window.surface.with_pending_state(|state| {
            state.size = Some(size);
            state.states.unset(smithay::reexports::wayland_protocols::xdg::shell::server::xdg_toplevel::State::Maximized);
        });
        window.surface.send_configure();
        true
    }

    /// Returns whether a window currently has a saved maximized geometry.
    pub fn is_toplevel_maximized(&self, surface: &WlSurface) -> bool {
        self.toplevels.iter().any(|window| {
            window.surface.alive()
                && window.surface.wl_surface() == surface
                && window.restore_geometry.is_some()
        })
    }

    /// Raises a managed toplevel to the top of its workspace's stacking order.
    ///
    /// The vector remains bottom-to-top, matching scene rendering and hit testing.
    /// Returns false for unmanaged surfaces or windows on another workspace.
    pub fn raise_toplevel(&mut self, surface: &WlSurface) -> bool {
        self.remove_dead_toplevels();

        let Some(index) = self
            .toplevels
            .iter()
            .position(|toplevel| toplevel.surface.wl_surface() == surface)
        else {
            return false;
        };

        if self.toplevels[index].workspace != self.active_workspace {
            return false;
        }

        let toplevel = self.toplevels.remove(index);
        self.toplevels.push(toplevel);
        true
    }

    /// Swaps two mapped windows in the active workspace's tile insertion order.
    ///
    /// This order is independent from visual stacking, so changing the tile
    /// arrangement does not unexpectedly raise or lower either application.
    pub fn swap_tiling_order(&mut self, first: &WlSurface, second: &WlSurface) -> bool {
        if first == second {
            return false;
        }

        self.remove_dead_toplevels();
        let first_index = self.toplevels.iter().position(|window| {
            window.surface.wl_surface() == first
                && window.mapped
                && window.workspace == self.active_workspace
        });
        let second_index = self.toplevels.iter().position(|window| {
            window.surface.wl_surface() == second
                && window.mapped
                && window.workspace == self.active_workspace
        });

        let (Some(first_index), Some(second_index)) = (first_index, second_index) else {
            return false;
        };

        let first_order = self.toplevels[first_index].tiling_order;
        self.toplevels[first_index].tiling_order = self.toplevels[second_index].tiling_order;
        self.toplevels[second_index].tiling_order = first_order;
        true
    }

    /// Returns mapped logical tiles in tile order. A tab group contributes
    /// exactly one entry: its currently active member.
    pub(crate) fn mapped_toplevels_for_tiling(
        &self,
    ) -> Vec<(&ToplevelSurface, Point<i32, smithay::utils::Logical>)> {
        let mut windows: Vec<_> = self
            .toplevels
            .iter()
            .filter(|window| {
                window.surface.alive()
                    && window.mapped
                    && window.workspace == self.active_workspace
                    && !window.floating
                    && !window.minimized
                    && window.restore_geometry.is_none()
                    && self.is_active_tab_member(window.surface.wl_surface())
            })
            .collect();
        windows.sort_unstable_by_key(|window| window.tiling_order);
        windows
            .into_iter()
            .map(|window| (&window.surface, window.location))
            .collect()
    }

    /// Reports whether a surface is the visible member of its active-workspace group.
    pub(crate) fn is_active_tab_member(&self, surface: &WlSurface) -> bool {
        self.tab_group_for_surface(surface)
            .is_none_or(|group| group.active() == surface)
    }

    /// Returns all members of the group containing a surface, or the surface
    /// itself when it is not grouped. The returned handles are owned snapshots.
    fn geometry_targets_for_surface(&self, surface: &WlSurface) -> Vec<WlSurface> {
        self.tab_group_for_surface(surface)
            .map(|group| group.members().to_vec())
            .unwrap_or_else(|| vec![surface.clone()])
    }

    /// Returns the active-workspace geometry needed to begin a window move.
    ///
    /// The position is the compositor-owned toplevel origin, while the size
    /// comes from the current XDG window geometry. Unmapped, dead, and
    /// background-workspace surfaces are deliberately excluded.
    pub(crate) fn mapped_toplevel_drag_geometry(
        &self,
        surface: &WlSurface,
    ) -> Option<((i32, i32), (i32, i32))> {
        let toplevel = self.toplevels.iter().find(|window| {
            window.surface.alive()
                && window.mapped
                && window.workspace == self.active_workspace
                && window.surface.wl_surface() == surface
        })?;
        let geometry = Window::new_wayland_window(toplevel.surface.clone()).geometry();
        if geometry.size.w <= 0 || geometry.size.h <= 0 {
            return None;
        }
        Some((
            (toplevel.location.x, toplevel.location.y),
            (geometry.size.w, geometry.size.h),
        ))
    }

    /// Sets the logical position of a managed toplevel.
    ///
    /// Returns `false` when the surface is not a managed toplevel.
    pub fn set_toplevel_location(&mut self, surface: &WlSurface, location: (i32, i32)) -> bool {
        self.remove_dead_toplevels();

        let Some(toplevel) = self
            .toplevels
            .iter_mut()
            .find(|toplevel| toplevel.surface.wl_surface() == surface)
        else {
            return false;
        };

        toplevel.location = Point::from(location);
        true
    }

    /// Atomically updates a managed toplevel's logical origin and requested size.
    ///
    /// The location is committed to compositor state before the bounded XDG
    /// configure is sent, so hit testing and rendering observe one coherent
    /// geometry transition. The client remains responsible for committing a
    /// buffer at the configured dimensions.
    pub fn set_toplevel_geometry(
        &mut self,
        surface: &WlSurface,
        location: (i32, i32),
        requested_size: (i32, i32),
    ) -> bool {
        self.remove_dead_toplevels();

        let targets = self.geometry_targets_for_surface(surface);
        let (width, height) = Self::bounded_window_size(requested_size);
        let mut updated = false;
        for target in targets {
            if let Some(toplevel) = self
                .toplevels
                .iter_mut()
                .find(|toplevel| toplevel.surface.wl_surface() == &target)
            {
                toplevel.location = Point::from(location);
                // An explicit geometry placement (including Snap) supersedes
                // any previously saved maximized geometry.
                toplevel.restore_geometry = None;
                toplevel.surface.with_pending_state(|state| {
                    state.size = Some(Size::from((width, height)));
                    state.states.unset(
                        smithay::reexports::wayland_protocols::xdg::shell::server::xdg_toplevel::State::Maximized,
                    );
                });
                toplevel.surface.send_configure();
                updated = true;
            }
        }
        updated
    }

    /// Requests a bounded logical size for a managed toplevel.
    ///
    /// The size is sent through the XDG configure handshake; clients remain
    /// responsible for committing a buffer at the configured dimensions.
    /// Returns false when the surface is not managed or has been destroyed.
    pub fn resize_toplevel(&mut self, surface: &WlSurface, requested: (i32, i32)) -> bool {
        self.remove_dead_toplevels();

        let Some(toplevel) = self
            .toplevels
            .iter()
            .find(|toplevel| toplevel.surface.wl_surface() == surface)
        else {
            return false;
        };

        let (width, height) = Self::bounded_window_size(requested);
        toplevel.surface.with_pending_state(|state| {
            state.size = Some(Size::from((width, height)));
        });
        toplevel.surface.send_configure();
        true
    }

    /// Clamps client-independent size requests to the compositor's supported range.
    pub fn bounded_window_size(requested: (i32, i32)) -> (i32, i32) {
        (
            requested
                .0
                .clamp(Self::MIN_WINDOW_WIDTH, Self::MAX_WINDOW_WIDTH),
            requested
                .1
                .clamp(Self::MIN_WINDOW_HEIGHT, Self::MAX_WINDOW_HEIGHT),
        )
    }

    /// Updates mapping state when a toplevel's buffer changes.
    pub fn update_surface_buffer(
        &mut self,
        surface: &WlSurface,
        mapped: Option<bool>,
    ) -> Option<bool> {
        self.remove_dead_toplevels();

        if let Some(mapped) = mapped
            && let Some(toplevel) = self
                .toplevels
                .iter_mut()
                .find(|toplevel| toplevel.surface.wl_surface() == surface)
        {
            // A buffer replacement on an already mapped surface is not a
            // mapping transition. Returning None avoids reapplying focus on
            // every subsequent content update.
            if toplevel.mapped == mapped {
                return None;
            }

            toplevel.mapped = mapped;
            return Some(mapped);
        }

        None
    }

    /// Removes destroyed toplevel records and prunes unmapped tab members.
    ///
    /// Tab membership is valid only while its toplevel remains mapped. When
    /// the active member disappears, prefer another visible member; if every
    /// remaining member is minimized, retain the first live member as the
    /// group's stable selection until one is restored.
    ///
    /// Returns whether window or tab-group state changed.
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
    pub fn window_count(&self) -> usize {
        self.toplevels
            .iter()
            .filter(|toplevel| toplevel.surface.alive())
            .count()
    }

    /// Returns the number of currently mapped toplevels.
    pub fn mapped_window_count(&self) -> usize {
        self.toplevels
            .iter()
            .filter(|toplevel| toplevel.surface.alive() && toplevel.mapped)
            .count()
    }

    /// Returns the alive, mapped toplevels on the active workspace.
    ///
    /// Windows on inactive workspaces remain managed but are excluded from
    /// operations that select a visible window, such as initial placement.
    pub fn mapped_toplevels(&self) -> impl Iterator<Item = &ToplevelSurface> {
        self.toplevels
            .iter()
            .filter(|toplevel| {
                toplevel.surface.alive()
                    && toplevel.mapped
                    && toplevel.workspace == self.active_workspace
                    && !toplevel.minimized
            })
            .map(|toplevel| &toplevel.surface)
    }

    /// Returns mapped toplevels and their logical positions in registration order.
    pub(crate) fn mapped_toplevels_with_location(
        &self,
    ) -> impl Iterator<Item = (&ToplevelSurface, Point<i32, smithay::utils::Logical>)> {
        self.toplevels
            .iter()
            .filter(|toplevel| {
                toplevel.surface.alive()
                    && toplevel.mapped
                    && toplevel.workspace == self.active_workspace
                    && !toplevel.minimized
            })
            .map(|toplevel| (&toplevel.surface, toplevel.location))
    }

    /// Returns only the visible toplevel from each tab group for composition.
    /// The complete mapped list remains available to focus and Exposé logic.
    pub(crate) fn visible_toplevels_with_location(
        &self,
    ) -> impl Iterator<Item = (&ToplevelSurface, Point<i32, smithay::utils::Logical>)> {
        self.mapped_toplevels_with_location()
            .filter(|(surface, _)| self.is_active_tab_member(surface.wl_surface()))
    }

    /// Reports whether the topmost mapped window on the active workspace is fullscreen.
    pub(crate) fn active_window_is_fullscreen(&self) -> bool {
        use smithay::reexports::wayland_protocols::xdg::shell::server::xdg_toplevel;

        self.visible_toplevels_with_location()
            .last()
            .is_some_and(|(surface, _)| {
                surface
                    .current_state()
                    .states
                    .contains(xdg_toplevel::State::Fullscreen)
            })
    }

    /// Returns the topmost mapped toplevel on the active workspace.
    pub(crate) fn active_workspace_surface(&self) -> Option<WlSurface> {
        self.toplevels
            .iter()
            .rev()
            .find(|toplevel| {
                toplevel.surface.alive()
                    && toplevel.mapped
                    && toplevel.workspace == self.active_workspace
                    && !toplevel.minimized
                    && self.is_active_tab_member(toplevel.surface.wl_surface())
            })
            .map(|toplevel| toplevel.surface.wl_surface().clone())
    }
}

#[cfg(test)]
mod tests {
    use super::WindowManager;

    #[test]
    fn window_size_is_clamped_to_supported_bounds() {
        assert_eq!(WindowManager::bounded_window_size((1, 1)), (320, 240));
        assert_eq!(
            WindowManager::bounded_window_size((9000, 9000)),
            (3840, 2160)
        );
    }

    #[test]
    fn window_size_preserves_supported_dimensions() {
        assert_eq!(WindowManager::bounded_window_size((1280, 720)), (1280, 720));
    }
}
