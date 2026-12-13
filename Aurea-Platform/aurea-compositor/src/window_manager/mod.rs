// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Top-level window management.

mod model;
pub use model::{SnapGroup, TilingTabGroup, WindowManager};
use model::ManagedToplevel;

use crate::tiling::TileRect;
use smithay::{
    desktop::Window,
    reexports::wayland_server::protocol::wl_surface::WlSurface,
    utils::{Point, Size},
    wayland::shell::xdg::ToplevelSurface,
};

pub(crate) use aurea_desktop_api::window_chrome::WindowCaptionAction as CaptionAction;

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
