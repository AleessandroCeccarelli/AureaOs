// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! The layout to the full list of outputs.

use aurea_desktop_api::display::{DisplayDescriptor, DisplayLayout};
use aurea_wayland::WaylandOutputDescription;

use super::adapter::output_description;

/// Every display that is connected, enabled in `layout` and has a current
/// mode. Displays without a placement are not published. The order follows
/// `displays`; the Wayland layer orders globals by output id.
pub fn output_descriptions(
    displays: &[DisplayDescriptor],
    layout: &DisplayLayout,
) -> Vec<WaylandOutputDescription> {
    displays
        .iter()
        .filter_map(|display| {
            let placement = layout
                .placements
                .iter()
                .find(|placement| placement.display == display.id)?;
            output_description(display, placement)
        })
        .collect()
}
