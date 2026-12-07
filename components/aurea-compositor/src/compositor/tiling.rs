// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Applies the pure tiling engine to mapped XDG toplevels.

use smithay::{
    reexports::wayland_server::protocol::wl_surface::WlSurface,
};

use crate::{
    tiling::{TileRect, automatic_layout},
    window_manager::WindowManager,
};

use super::AureaCompositor;

/// Recalculates each enabled output's active-workspace layout.
///
/// Fullscreen windows and floating workspaces are left untouched. Windows
/// retain their output assignment based on their current logical top-left
/// position; unplaced windows fall back to the primary enabled output.
pub(crate) fn retile_active_workspace(compositor: &mut AureaCompositor) -> bool {
    use smithay::reexports::wayland_protocols::xdg::shell::server::xdg_toplevel;

    let outputs: Vec<TileRect> = compositor
        .output_manager
        .registry()
        .iter()
        .filter(|output| output.is_enabled())
        .filter_map(|output| {
            let bounds = compositor
                .output_manager
                .logical_bounds(output.id())
                .ok()
                .flatten()?;
            let origin = bounds.origin();
            let size = bounds.size();
            TileRect::new(origin.x, origin.y, size.width, size.height)
        })
        .collect();

    let Some(primary_area) = outputs.first().copied() else {
        return false;
    };

    let config = compositor.tiling_configs[compositor.window_manager.active_workspace()];
    if config.mode == crate::tiling::TilingMode::Floating {
        return false;
    }

    let windows: Vec<(WlSurface, (i32, i32))> = compositor
        .window_manager
        .mapped_toplevels_for_tiling()
        .into_iter()
        .filter(|(surface, _)| {
            !surface
                .current_state()
                .states
                .contains(xdg_toplevel::State::Fullscreen)
        })
        .map(|(surface, location)| {
            (surface.wl_surface().clone(), (location.x, location.y))
        })
        .collect();

    if windows.is_empty() {
        return false;
    }

    let mut changed = false;
    let mut assigned_to_output = vec![false; windows.len()];

    for (output_index, area) in outputs.iter().copied().enumerate() {
        let mut output_windows = Vec::new();
        let mut output_indices = Vec::new();

        for (index, (surface, (x, y))) in windows.iter().enumerate() {
            if assigned_to_output[index] {
                continue;
            }
            let contains = *x >= area.x
                && *y >= area.y
                && *x < area.x.saturating_add(area.width)
                && *y < area.y.saturating_add(area.height);

            // A point outside every output is assigned to the primary output
            // in the fallback pass below.
            if contains {
                output_windows.push(surface.clone());
                output_indices.push(index);
                assigned_to_output[index] = true;
            } else if output_index == 0
                && !outputs.iter().any(|candidate| {
                    *x >= candidate.x
                        && *y >= candidate.y
                        && *x < candidate.x.saturating_add(candidate.width)
                        && *y < candidate.y.saturating_add(candidate.height)
                })
            {
                output_windows.push(surface.clone());
                output_indices.push(index);
                assigned_to_output[index] = true;
            }
        }

        if output_windows.is_empty() {
            continue;
        }

        let assignments = automatic_layout(area, &output_windows, config);
        if assignments.len() != output_windows.len()
            || assignments.iter().any(|tile| {
                tile.rect.width < WindowManager::MIN_WINDOW_WIDTH
                    || tile.rect.height < WindowManager::MIN_WINDOW_HEIGHT
            })
        {
            continue;
        }

        for (assignment, index) in assignments.into_iter().zip(output_indices) {
            let rect = assignment.rect;
            let surface = assignment.window;
            compositor
                .window_manager
                .set_toplevel_location(&surface, (rect.x, rect.y));
            compositor
                .window_manager
                .resize_toplevel(&surface, (rect.width, rect.height));
            changed = true;
        }
    }

    // Defensive fallback for any window whose output could not be resolved.
    let fallback: Vec<(usize, WlSurface)> = windows
        .iter()
        .enumerate()
        .filter(|(index, _)| !assigned_to_output[*index])
        .map(|(index, (surface, _))| (index, surface.clone()))
        .collect();
    if !fallback.is_empty() {
        let fallback_windows: Vec<WlSurface> =
            fallback.iter().map(|(_, surface)| surface.clone()).collect();
        let assignments = automatic_layout(primary_area, &fallback_windows, config);
        if assignments.len() == fallback.len()
            && assignments.iter().all(|tile| {
                tile.rect.width >= WindowManager::MIN_WINDOW_WIDTH
                    && tile.rect.height >= WindowManager::MIN_WINDOW_HEIGHT
            })
        {
            for (assignment, (index, _)) in assignments.into_iter().zip(fallback) {
                let rect = assignment.rect;
                let surface = assignment.window;
                compositor
                    .window_manager
                    .set_toplevel_location(&surface, (rect.x, rect.y));
                compositor
                    .window_manager
                    .resize_toplevel(&surface, (rect.width, rect.height));
                changed = true;
            }
        }
    }

    if changed {
        compositor.request_all_output_frames();
    }
    changed
}
