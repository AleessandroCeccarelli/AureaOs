// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Panel Raster
// Copyright (C) 2026 Alessandro Ceccarelli

//! The system OSD plate: dark translucent material, percentage and level bar.
//! The Fluent icon is a separate element drawn above it.

use aurea_desktop_api::desktop::DockPresentationRect;
use aurea_desktop_api::desktop_interaction::osd::layout as osd_layout;
use aurea_desktop_api::desktop_interaction::{OsdKind, OsdSnapshot};
use aurea_human_interfaces::{RadiusRole, resolve_radius};

use crate::{PanelStyle, RasterSurface};

/// Dark, semi-transparent plate of the OSD; the same in Light and Dark themes.
const OSD_PLATE: [u8; 4] = [28, 28, 30, 214];
const OSD_PLATE_BORDER: [u8; 4] = [255, 255, 255, 36];
const OSD_TEXT: [u8; 3] = [245, 245, 245];
const OSD_TRACK: [u8; 4] = [255, 255, 255, 64];
const OSD_FILL: [u8; 4] = [255, 255, 255, 238];

pub fn osd_plate(style: &PanelStyle, osd: &OsdSnapshot) -> Result<RasterSurface, String> {
    let plate = DockPresentationRect {
        x: 0.0,
        y: 0.0,
        width: osd_layout::PLATE_WIDTH,
        height: osd_layout::PLATE_HEIGHT,
    };
    let mut canvas = style.canvas(plate.width, plate.height)?;
    let radius =
        resolve_radius(RadiusRole::Panel).expect("canonical panel radius token must resolve");
    canvas.fill_round(plate, radius, OSD_PLATE_BORDER);
    canvas.fill_round(
        DockPresentationRect {
            x: 1.0,
            y: 1.0,
            width: plate.width - 2.0,
            height: plate.height - 2.0,
        },
        radius - 1.0,
        OSD_PLATE,
    );

    let shown_level = if osd.event.kind == OsdKind::Volume && osd.event.muted {
        0
    } else {
        osd.event.level_percent
    };
    let label = format!("{shown_level}%");
    let approx_width = label.chars().count() as f32 * 18.0 * 0.58;
    canvas.text(
        &label,
        (plate.width - approx_width) / 2.0,
        osd_layout::ICON_SIZE + osd_layout::PADDING + 26.0,
        18.0,
        OSD_TEXT,
    )?;

    let bar = osd_layout::bar_rect(plate);
    canvas.blend_round(bar, bar.height / 2.0, OSD_TRACK);
    let fill = osd_layout::bar_fill_rect(bar, shown_level);
    if fill.width >= 1.0 {
        canvas.blend_round(
            DockPresentationRect {
                width: fill.width.max(bar.height),
                ..fill
            },
            bar.height / 2.0,
            OSD_FILL,
        );
    }
    canvas.finish()
}
