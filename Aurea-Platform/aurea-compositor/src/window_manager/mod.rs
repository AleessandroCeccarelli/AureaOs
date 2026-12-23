// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Top-level window management.
//!
//! This module is the stable facade for compositor window operations. State models and
//! operation families live in focused child modules; replacing an implementation must
//! preserve this facade's public method signatures and snapshot semantics.

mod model;
// State and operation modules remain private implementation details of this facade.
use model::ManagedToplevel;
pub use model::{SnapGroup, TilingTabGroup, WindowManager};

use crate::tiling::TileRect;
use smithay::{
    desktop::Window,
    reexports::wayland_server::protocol::wl_surface::WlSurface,
    utils::{Point, Size},
    wayland::shell::xdg::ToplevelSurface,
};

pub(crate) use aurea_desktop_api::window_chrome::WindowCaptionAction as CaptionAction;

mod geometry;
mod lifecycle;
mod motion;
mod queries;
mod snap_groups;
mod state;
mod tab_groups;
mod tiling;
mod workspace;
mod workspace_registry;
pub use workspace_registry::{RemovedWorkspace, WorkspaceEntry, WorkspaceId, WorkspaceRegistry};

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
        let workspace_id = self.workspace_registry.active();
        self.toplevels.push(ManagedToplevel {
            dock_window_id,
            workspace_id,
            surface,
            mapped: false,
            location: Point::from((0, 0)),
            workspace: self.active_workspace,
            tiling_order,
            floating: false,
            minimized: false,
            restore_geometry: None,
            vertical_restore_geometry: None,
        });
    }
}

#[cfg(test)]
#[path = "../../tests/unit/window_manager/mod_tests.rs"]
mod tests;
