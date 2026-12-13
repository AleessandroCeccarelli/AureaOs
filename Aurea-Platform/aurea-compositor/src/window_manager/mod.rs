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

pub(crate) use aurea_desktop_api::window_chrome::WindowCaptionAction as CaptionAction;

/// Manages the lifecycle and stacking order of XDG toplevel windows.
#[derive(Default)]
pub struct WindowManager {
    /// Bottom-to-top stacking order; the final entry is visually topmost.
    toplevels: Vec<ManagedToplevel>,
    active_workspace: usize,
    /// Stable ordering used by the tiling tree, independent of visual stacking.
    next_tiling_order: u64,
    /// Monotonic identity for Dock entries; never derived from client-controlled metadata.
    next_dock_window_id: u64,
    /// Compositor-owned tab groups, scoped to their creating workspace.
    tab_groups: Vec<TilingTabGroup>,
    next_tab_group_id: u64,
    /// Recoverable multi-window Snap arrangements, distinct from tab stacks.
    snap_groups: Vec<SnapGroup>,
    next_snap_group_id: u64,
    /// Interruptible visual transitions keyed by their Wayland toplevel surface.
    transitions: Vec<(WlSurface, aurea_desktop_api::window_style::WindowTransition)>,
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

/// A completed multi-window Snap arrangement. Each member keeps its own
/// Wayland surface and assigned output-local destination; no surfaces are cloned.
#[derive(Clone)]
pub struct SnapGroup {
    pub id: u64,
    pub workspace: usize,
    pub output: TileRect,
    members: Vec<(WlSurface, TileRect)>,
}

impl SnapGroup {
    pub fn members(&self) -> &[(WlSurface, TileRect)] {
        &self.members
    }

    pub fn member_count(&self) -> usize {
        self.members.len()
    }
}

struct ManagedToplevel {
    dock_window_id: u64,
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

mod geometry;
mod lifecycle;
mod motion;
mod queries;
mod snap_groups;
mod state;
mod tab_groups;
mod tiling;
mod workspace;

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

        let dock_window_id = self.next_dock_window_id;
        self.next_dock_window_id = self.next_dock_window_id.saturating_add(1);
        let tiling_order = self.next_tiling_order;
        self.next_tiling_order = self.next_tiling_order.saturating_add(1);
        self.toplevels.push(ManagedToplevel {
            dock_window_id,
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
