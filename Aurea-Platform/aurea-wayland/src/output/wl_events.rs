// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! The `wl_output` event burst, gated by the version the client bound.

use wayland_server::{
    Resource,
    protocol::wl_output::{Mode, Subpixel, WlOutput},
};

use super::{description::WaylandOutputDescription, scale::integer_scale};

/// Sends the full description followed by `done`. Used when a client binds
/// and whenever an output changes.
pub fn send_description(resource: &WlOutput, output: &WaylandOutputDescription, first_bind: bool) {
    let version = resource.version();
    resource.geometry(
        output.position.0,
        output.position.1,
        i32::try_from(output.physical_width_mm).unwrap_or(i32::MAX),
        i32::try_from(output.physical_height_mm).unwrap_or(i32::MAX),
        Subpixel::Unknown,
        output.make.clone(),
        output.model.clone(),
        output.transform.to_protocol(),
    );
    resource.mode(
        Mode::Current | Mode::Preferred,
        i32::try_from(output.mode.width_px).unwrap_or(i32::MAX),
        i32::try_from(output.mode.height_px).unwrap_or(i32::MAX),
        i32::try_from(output.mode.refresh_millihz).unwrap_or(i32::MAX),
    );
    if version >= 2 {
        resource.scale(integer_scale(output.scale_120));
    }
    if version >= 4 {
        // The name never changes for a global; only the first burst carries it.
        if first_bind {
            resource.name(output.name.clone());
        }
        resource.description(output.description.clone());
    }
    if version >= 2 {
        resource.done();
    }
}
