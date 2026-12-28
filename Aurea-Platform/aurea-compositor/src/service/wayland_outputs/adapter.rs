// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! One display and its placement to one output description.

use aurea_desktop_api::display::{DisplayDescriptor, DisplayPlacement};
use aurea_wayland::{WaylandOutputDescription, WaylandOutputMode, WaylandOutputTransform};

use super::identity::output_id;

/// Text for outputs whose maker and model are not known. These are protocol
/// identifiers, not user-facing strings.
const UNKNOWN_TEXT: &str = "Unknown";

/// The output a client should see for `display` at `placement`, or `None` when
/// the display is not usable: disconnected, disabled, or without a current mode.
pub fn output_description(
    display: &DisplayDescriptor,
    placement: &DisplayPlacement,
) -> Option<WaylandOutputDescription> {
    if !display.connected || !placement.enabled || placement.display != display.id {
        return None;
    }
    let mode = display.current_mode?;
    let (width_mm, height_mm) = display
        .capabilities
        .physical_size
        .map_or((0, 0), |size| (size.width_mm, size.height_mm));
    Some(WaylandOutputDescription {
        id: output_id(display.id),
        name: display.name.clone(),
        description: display.name.clone(),
        make: UNKNOWN_TEXT.to_owned(),
        model: UNKNOWN_TEXT.to_owned(),
        physical_width_mm: width_mm,
        physical_height_mm: height_mm,
        position: (placement.position.x, placement.position.y),
        mode: WaylandOutputMode {
            width_px: mode.width(),
            height_px: mode.height(),
            refresh_millihz: mode.refresh_millihz(),
        },
        scale_120: placement.scale.numerator(),
        transform: WaylandOutputTransform::Normal,
    })
}
