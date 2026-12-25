// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Initial placement policy for newly mapped toplevel windows.

use smithay::{
    reexports::wayland_server::protocol::wl_surface::WlSurface,
    wayland::compositor::{SurfaceAttributes, with_states},
};

use crate::render::{
    buffer_transform::BufferTransform,
    shm_surface::surface_snapshot,
    wayland_adapter::buffer_transform_from_smithay,
};

use super::AureaCompositor;

/// Centers the first mapped window in the first enabled output.
///
/// Later windows keep their compositor-assigned position until a full
/// placement and tiling policy is introduced. Buffer scale and transform are
/// respected so the calculation uses logical, not physical, dimensions.
pub(crate) fn center_first_mapped_window(compositor: &mut AureaCompositor, surface: &WlSurface) {
    let Some(first_mapped_surface) = compositor
        .window_manager
        .mapped_toplevels()
        .next()
        .map(|toplevel| toplevel.wl_surface().clone())
    else {
        return;
    };

    if first_mapped_surface != *surface {
        return;
    }

    let Some(snapshot) = surface_snapshot(surface) else {
        return;
    };

    let (buffer_scale, transform): (i32, BufferTransform) = with_states(surface, |states| {
        let mut attributes = states.cached_state.get::<SurfaceAttributes>();
        let current = attributes.current();
        (
            current.buffer_scale,
            buffer_transform_from_smithay(current.buffer_transform),
        )
    });

    if buffer_scale <= 0 {
        return;
    }

    let (buffer_width, buffer_height) = if transform.swaps_dimensions() {
        (snapshot.height(), snapshot.width())
    } else {
        (snapshot.width(), snapshot.height())
    };

    let window_size = (
        f64::from(buffer_width) / f64::from(buffer_scale),
        f64::from(buffer_height) / f64::from(buffer_scale),
    );

    let Some(output) = compositor
        .output_manager
        .registry()
        .iter()
        .find(|output| output.is_enabled())
    else {
        return;
    };
    let Some(bounds) = compositor
        .output_manager
        .logical_bounds(output.id())
        .ok()
        .flatten()
    else {
        return;
    };

    let origin = bounds.origin();
    let size = bounds.size();
    let Some(window_id) = compositor.window_protocols.id_for_surface(surface) else {
        return;
    };
    let work_area = aurea_windowing::WindowGeometry::new(
        origin.x,
        origin.y,
        size.width,
        size.height,
    );

    // Placement policy and the authoritative result belong to aurea-windowing.
    // The transitional manager only translates the chosen origin into XDG configure.
    let Ok(geometry) = compositor
        .windowing
        .native
        .center_window_in_work_area(window_id, work_area)
    else {
        return;
    };

    if compositor
        .window_manager
        .set_toplevel_location(surface, (geometry.x, geometry.y))
    {
        compositor.synchronize_native_window_geometry(surface);
    }
}

#[cfg(test)]
#[path = "../../tests/unit/compositor/window_placement_tests.rs"]
mod tests;
