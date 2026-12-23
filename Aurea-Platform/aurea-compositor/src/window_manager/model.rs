// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Core window-manager state models.

use smithay::{
    reexports::wayland_server::protocol::wl_surface::WlSurface,
    utils::{Point, Size},
    wayland::shell::xdg::ToplevelSurface,
};

use crate::tiling::TileRect;

#[derive(Default)]
pub struct WindowManager {
    /// Bottom-to-top stacking order; the final entry is visually topmost.
    pub(super) toplevels: Vec<ManagedToplevel>,
    pub(super) active_workspace: usize,
    /// Stable workspace identities; legacy indices remain a projection during migration.
    pub(super) workspace_registry: super::WorkspaceRegistry,
    /// Stable ordering used by the tiling tree, independent of visual stacking.
    pub(super) next_tiling_order: u64,
    /// Monotonic identity for Dock entries; never derived from client-controlled metadata.
    pub(super) next_dock_window_id: u64,
    /// Compositor-owned tab groups, scoped to their creating workspace.
    pub(super) tab_groups: Vec<TilingTabGroup>,
    pub(super) next_tab_group_id: u64,
    /// Recoverable multi-window Snap arrangements, distinct from tab stacks.
    pub(super) snap_groups: Vec<SnapGroup>,
    pub(super) next_snap_group_id: u64,
    /// Interruptible visual transitions keyed by their Wayland toplevel surface.
    pub(super) transitions: Vec<(WlSurface, aurea_desktop_api::window_style::WindowTransition)>,
    /// Surfaces hidden by the current Show Desktop toggle, restored on the next activation.
    pub(super) show_desktop_restore: Vec<WlSurface>,
}

/// A tabbed stack occupying one logical tile.
#[derive(Clone)]
pub struct TilingTabGroup {
    pub id: u64,
    /// Stable owner identity; `workspace` is only the current display-order projection.
    pub workspace_id: super::WorkspaceId,
    pub workspace: usize,
    pub(super) members: Vec<WlSurface>,
    pub(super) active: WlSurface,
}

/// A completed multi-window Snap arrangement. Each member keeps its own
/// Wayland surface and assigned output-local destination; no surfaces are cloned.
#[derive(Clone)]
pub struct SnapGroup {
    pub id: u64,
    /// Stable owner identity; `workspace` is only the current display-order projection.
    pub workspace_id: super::WorkspaceId,
    pub workspace: usize,
    pub output: TileRect,
    pub(super) members: Vec<(WlSurface, TileRect)>,
}

pub(super) struct ManagedToplevel {
    pub(super) dock_window_id: u64,
    pub(super) surface: ToplevelSurface,
    pub(super) mapped: bool,
    pub(super) location: Point<i32, smithay::utils::Logical>,
    /// Stable workspace owner; the index is retained as a fast scene projection.
    pub(super) workspace_id: super::WorkspaceId,
    pub(super) workspace: usize,
    pub(super) tiling_order: u64,
    /// User-detached windows are excluded from automatic tiling until reattached.
    pub(super) floating: bool,
    pub(super) minimized: bool,
    pub(super) restore_geometry: Option<(
        Point<i32, smithay::utils::Logical>,
        Size<i32, smithay::utils::Logical>,
    )>,
    /// Geometry saved while the window is vertically maximized.
    pub(super) vertical_restore_geometry: Option<(
        Point<i32, smithay::utils::Logical>,
        Size<i32, smithay::utils::Logical>,
    )>,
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

impl SnapGroup {
    pub fn members(&self) -> &[(WlSurface, TileRect)] {
        &self.members
    }

    pub fn member_count(&self) -> usize {
        self.members.len()
    }
}
