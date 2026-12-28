// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! The `zxdg_output_v1` event burst.

use wayland_protocols::xdg::xdg_output::zv1::server::zxdg_output_v1::ZxdgOutputV1;
use wayland_server::Resource;

use super::{description::WaylandOutputDescription, scale::logical_rect};

/// Sends logical position and size. From version 3 the following
/// `wl_output.done` ends the burst; older versions get their own `done`.
pub fn send_logical(resource: &ZxdgOutputV1, output: &WaylandOutputDescription, first_bind: bool) {
    let version = resource.version();
    let rect = logical_rect(output);
    resource.logical_position(rect.x, rect.y);
    resource.logical_size(rect.width, rect.height);
    if first_bind && version >= 2 {
        resource.name(output.name.clone());
        resource.description(output.description.clone());
    }
    if version < 3 {
        resource.done();
    }
}
