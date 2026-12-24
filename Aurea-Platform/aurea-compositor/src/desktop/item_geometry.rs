// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Per-output geometry for native desktop item artwork.

use aurea_desktop_api::desktop::DesktopItemId;
use crate::render::buffer_transform::BufferTransform;

use crate::{
    desktop::DesktopItemsSnapshot,
    render::geometry::{
        SurfaceGeometry, SurfaceScissor, surface_geometry, surface_geometry_with_fractional_scale,
        transform_geometry_for_output,
    },
    renderer::RenderTarget,
};

/// Native desktop artwork is laid out in logical pixels, independent of output DPI.
pub(crate) const DESKTOP_ICON_LOGICAL_SIZE: u32 = 64;

/// One desktop icon clipped to a single physical output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DesktopItemDrawGeometry {
    pub(crate) item_id: DesktopItemId,
    pub(crate) is_selected: bool,
    pub(crate) geometry: SurfaceGeometry,
    pub(crate) scissor: SurfaceScissor,
}

/// Resolves desktop item artwork against one output.
///
/// Positions are global logical coordinates. Each output gets its own physical
/// destination, exact fractional scale when configured, output transform and
/// clipping rectangle. Items outside this output are omitted.
pub(crate) fn desktop_item_geometries(
    snapshot: &DesktopItemsSnapshot,
    target: &RenderTarget,
) -> Vec<DesktopItemDrawGeometry> {
    let mut result = Vec::new();

    for item in snapshot.items() {
        let position = item.position();
        let Some(geometry) = (if let Some(scale) = target.fractional_scale() {
            surface_geometry_with_fractional_scale(
                (position.x, position.y),
                (DESKTOP_ICON_LOGICAL_SIZE, DESKTOP_ICON_LOGICAL_SIZE),
                1,
                BufferTransform::Normal,
                target.logical_origin(),
                scale,
            )
        } else {
            surface_geometry(
                (position.x, position.y),
                (DESKTOP_ICON_LOGICAL_SIZE, DESKTOP_ICON_LOGICAL_SIZE),
                1,
                BufferTransform::Normal,
                target.logical_origin(),
                target.scale(),
            )
        }) else {
            // A malformed or overflowing saved position must not hide other icons.
            continue;
        };

        let Some(geometry) = transform_geometry_for_output(
            geometry,
            target.width(),
            target.height(),
            target.transform(),
        ) else {
            continue;
        };
        let Some(scissor) = geometry.scissor(target.width(), target.height()) else {
            continue;
        };

        result.push(DesktopItemDrawGeometry {
            item_id: item.id().clone(),
            is_selected: snapshot.is_selected(item.id()),
            geometry,
            scissor,
        });
    }

    result
}

#[cfg(test)]
#[path = "../../tests/unit/desktop/item_geometry_tests.rs"]
mod tests;
