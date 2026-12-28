// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shared builders for the output tests.

use aurea_wayland::{
    WaylandOutputDescription, WaylandOutputId, WaylandOutputMode, WaylandOutputTransform,
};

pub fn output(id: u64, name: &str) -> WaylandOutputDescription {
    WaylandOutputDescription {
        id: WaylandOutputId(id),
        name: name.to_owned(),
        description: format!("Panel {name}"),
        make: "Lenovo".to_owned(),
        model: "330-15AST".to_owned(),
        physical_width_mm: 344,
        physical_height_mm: 193,
        position: (0, 0),
        mode: WaylandOutputMode {
            width_px: 1920,
            height_px: 1080,
            refresh_millihz: 60_000,
        },
        scale_120: 120,
        transform: WaylandOutputTransform::Normal,
    }
}
