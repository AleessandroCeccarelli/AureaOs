// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Applies the pure tiling engine to mapped XDG toplevels.

use smithay::{
    reexports::wayland_server::protocol::wl_surface::WlSurface,
};

use crate::{
    tiling::{TilingConfig, TileRect, automatic_layout},
    window_manager::WindowManager,
};

use super::AureaCompositor;

/// Recalculates the active workspace layout and sends XDG size configures.
///
/// Fullscreen windows are left untouched. If the output is too small to honour
/// the compositor's minimum client dimensions, the existing layout is retained
/// rather than sending impossible tile sizes.
pub(crate) fn retile_active_workspace(compositor: &mut AureaCompositor) -> bool {
    use smithay::reexports::wayland_protocols::xdg::shell::server::xdg_toplevel;

    let Some(output) = compositor
        .output_manager
        .registry()
        .iter()
        .find(|output| output.is_enabled())
    else {
        return false;
    };
    let Some(bounds) = compositor
        .output_manager
        .logical_bounds(output.id())
        .ok()
        .flatten()
    else {
        return false;
    };

    let origin = bounds.origin();
    let size = bounds.size();
    let Some(work_area) = TileRect::new(origin.x, origin.y, size.width, size.height) else {
        return false;
    };

    let windows: Vec<WlSurface> = compositor
        .window_manager
        .mapped_toplevels()
        .filter(|surface| {
            !surface
                .current_state()
                .states
                .contains(xdg_toplevel::State::Fullscreen)
        })
        .map(|surface| surface.wl_surface().clone())
        .collect();

    if windows.is_empty() {
        return false;
    }

    let config = compositor.tiling_configs[compositor.window_manager.active_workspace()];
    let assignments = automatic_layout(work_area, &windows, config);
    if assignments.len() != windows.len()
        || assignments.iter().any(|tile| {
            tile.rect.width < WindowManager::MIN_WINDOW_WIDTH
                || tile.rect.height < WindowManager::MIN_WINDOW_HEIGHT
        })
    {
        return false;
    }

    for assignment in assignments {
        let surface = assignment.window;
        let rect = assignment.rect;
        compositor
            .window_manager
            .set_toplevel_location(&surface, (rect.x, rect.y));
        compositor
            .window_manager
            .resize_toplevel(&surface, (rect.width, rect.height));
    }

    compositor.request_all_output_frames();
    true
}
