// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! Builders for display descriptors and placements.

use aurea_desktop_api::display::{
    DisplayCapabilities, DisplayConnector, DisplayDescriptor, DisplayId, DisplayMode,
    DisplayPhysicalSize, DisplayPlacement, DisplayPosition, DisplayScale,
};

pub fn display(id: u128, name: &str) -> DisplayDescriptor {
    let mode = DisplayMode::new(1920, 1080, 60_000).unwrap();
    DisplayDescriptor {
        id: DisplayId(id),
        name: name.to_owned(),
        connector: DisplayConnector::EmbeddedDisplayPort,
        connected: true,
        supported_modes: vec![mode],
        current_mode: Some(mode),
        capabilities: DisplayCapabilities {
            physical_size: Some(DisplayPhysicalSize {
                width_mm: 344,
                height_mm: 193,
            }),
            ..DisplayCapabilities::default()
        },
    }
}

pub fn placement(id: u128, x: i32, y: i32) -> DisplayPlacement {
    DisplayPlacement {
        display: DisplayId(id),
        enabled: true,
        position: DisplayPosition::new(x, y),
        scale: DisplayScale::from_percent(100).unwrap(),
    }
}
