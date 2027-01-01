// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! Maps surface-local samples into the target raster.

use aurea_wayland::SurfaceBufferTransform;

use crate::scene::{SceneNode, SceneRect};

use super::{SoftwareRenderError, SoftwareSurface, blend::blend_pixel, target::RenderTarget};

#[derive(Clone, Copy)]
pub(super) struct RasterRegion {
    pub x_start: u32,
    pub x_end: u32,
    pub y_start: u32,
    pub y_end: u32,
    pub origin_x: i32,
    pub origin_y: i32,
    pub width: u32,
    pub height: u32,
    pub clip: SceneRect,
}

fn sample_logical_coordinate(origin: i32, index: u32, logical_extent: u32, pixels: u32) -> i64 {
    i64::from(origin)
        + (((u64::from(index) * 2 + 1) * u64::from(logical_extent)) / (u64::from(pixels) * 2))
            as i64
}

pub(super) fn rasterize_surface(
    target: RenderTarget,
    surface: &SoftwareSurface,
    output: &mut [u8],
) -> Result<(), SoftwareRenderError> {
    let Some(region) = region(target, surface)? else {
        return Ok(());
    };
    let pixels = surface.pixels();
    let node = surface.node();
    for target_y in region.y_start..region.y_end {
        let logical_y = sample_logical_coordinate(
            target.logical_bounds().y(),
            target_y,
            target.logical_bounds().height(),
            target.pixel_height(),
        );
        if logical_y < i64::from(region.clip.y())
            || logical_y >= i64::from(region.clip.y()) + i64::from(region.clip.height())
        {
            continue;
        }
        let source_y = u32::try_from(logical_y - i64::from(region.origin_y))
            .map_err(|_| SoftwareRenderError::InvalidSurfacePixels)?
            .min(region.height.saturating_sub(1));
        for target_x in region.x_start..region.x_end {
            let logical_x = sample_logical_coordinate(
                target.logical_bounds().x(),
                target_x,
                target.logical_bounds().width(),
                target.pixel_width(),
            );
            if logical_x < i64::from(region.clip.x())
                || logical_x >= i64::from(region.clip.x()) + i64::from(region.clip.width())
            {
                continue;
            }
            let source_x = u32::try_from(logical_x - i64::from(region.origin_x))
                .map_err(|_| SoftwareRenderError::InvalidSurfacePixels)?
                .min(region.width.saturating_sub(1));
            let Some((buffer_x, buffer_y)) = surface_sample(
                node,
                pixels.width,
                pixels.height,
                source_x,
                source_y,
                region.width,
                region.height,
            ) else {
                return Err(SoftwareRenderError::InvalidSurfacePixels);
            };
            let source_row = pixels
                .row(buffer_y)
                .ok_or(SoftwareRenderError::InvalidSurfacePixels)?;
            let source_start = usize::try_from(buffer_x)
                .ok()
                .and_then(|x| x.checked_mul(4))
                .ok_or(SoftwareRenderError::InvalidSurfacePixels)?;
            let source = source_row
                .get(source_start..source_start + 4)
                .ok_or(SoftwareRenderError::InvalidSurfacePixels)?;
            let target_index = usize::try_from(target_y)
                .ok()
                .and_then(|y| y.checked_mul(target.pixel_width() as usize))
                .and_then(|index| index.checked_add(target_x as usize))
                .and_then(|index| index.checked_mul(4))
                .ok_or(SoftwareRenderError::TargetTooLarge)?;
            let destination = output
                .get_mut(target_index..target_index + 4)
                .ok_or(SoftwareRenderError::TargetTooLarge)?;
            blend_pixel(destination, source, pixels.format, node.opacity());
        }
    }
    Ok(())
}

pub(super) fn region(
    target: RenderTarget,
    surface: &SoftwareSurface,
) -> Result<Option<RasterRegion>, SoftwareRenderError> {
    let node = surface.node();
    let bounds = node.bounds();
    let origin_x = bounds
        .x()
        .checked_add(node.buffer_offset().x)
        .ok_or(SoftwareRenderError::SurfaceOffsetOverflow)?;
    let origin_y = bounds
        .y()
        .checked_add(node.buffer_offset().y)
        .ok_or(SoftwareRenderError::SurfaceOffsetOverflow)?;
    let draw = SceneRect::new(origin_x, origin_y, bounds.width(), bounds.height())
        .ok_or(SoftwareRenderError::SurfaceOffsetOverflow)?;
    let target_bounds = target.logical_bounds();
    let Some(mut clipped) = intersection(draw, target_bounds) else {
        return Ok(None);
    };
    if let Some(clip) = node.clip() {
        let Some(next) = intersection(clipped, clip) else {
            return Ok(None);
        };
        clipped = next;
    }

    let (x_start, x_end) = logical_interval_to_pixels(
        clipped.x() - target_bounds.x(),
        clipped.width(),
        target_bounds.width(),
        target.pixel_width(),
    );
    let (y_start, y_end) = logical_interval_to_pixels(
        clipped.y() - target_bounds.y(),
        clipped.height(),
        target_bounds.height(),
        target.pixel_height(),
    );
    if x_start >= x_end || y_start >= y_end {
        return Ok(None);
    }
    Ok(Some(RasterRegion {
        x_start,
        x_end,
        y_start,
        y_end,
        origin_x,
        origin_y,
        width: bounds.width(),
        height: bounds.height(),
        clip: clipped,
    }))
}

pub(super) fn surface_sample(
    node: &SceneNode,
    buffer_width: u32,
    buffer_height: u32,
    local_x: u32,
    local_y: u32,
    surface_width: u32,
    surface_height: u32,
) -> Option<(u32, u32)> {
    let transform = node.buffer_transform();
    let scale = node.buffer_scale().get();
    let oriented_width = if transform.swaps_axes() {
        buffer_height
    } else {
        buffer_width
    };
    let oriented_height = if transform.swaps_axes() {
        buffer_width
    } else {
        buffer_height
    };
    if scale == 0 || oriented_width % scale != 0 || oriented_height % scale != 0 {
        return None;
    }
    let logical_width = oriented_width / scale;
    let logical_height = oriented_height / scale;
    if logical_width == 0 || logical_height == 0 || surface_width == 0 || surface_height == 0 {
        return None;
    }
    let x =
        u32::try_from(u64::from(local_x) * u64::from(oriented_width) / u64::from(surface_width))
            .ok()?
            .min(oriented_width - 1);
    let y =
        u32::try_from(u64::from(local_y) * u64::from(oriented_height) / u64::from(surface_height))
            .ok()?
            .min(oriented_height - 1);
    inverse_transform(transform, x, y, buffer_width, buffer_height)
}

fn inverse_transform(
    transform: SurfaceBufferTransform,
    x: u32,
    y: u32,
    width: u32,
    height: u32,
) -> Option<(u32, u32)> {
    let point = match transform {
        SurfaceBufferTransform::Normal => (x, y),
        SurfaceBufferTransform::Rotate90 => (width.checked_sub(1)?.checked_sub(y)?, x),
        SurfaceBufferTransform::Rotate180 => (
            width.checked_sub(1)?.checked_sub(x)?,
            height.checked_sub(1)?.checked_sub(y)?,
        ),
        SurfaceBufferTransform::Rotate270 => (y, height.checked_sub(1)?.checked_sub(x)?),
        SurfaceBufferTransform::Flipped => (width.checked_sub(1)?.checked_sub(x)?, y),
        SurfaceBufferTransform::Flipped90 => (y, x),
        SurfaceBufferTransform::Flipped180 => (x, height.checked_sub(1)?.checked_sub(y)?),
        SurfaceBufferTransform::Flipped270 => (
            width.checked_sub(1)?.checked_sub(y)?,
            height.checked_sub(1)?.checked_sub(x)?,
        ),
    };
    (point.0 < width && point.1 < height).then_some(point)
}

fn intersection(left: SceneRect, right: SceneRect) -> Option<SceneRect> {
    let x0 = i64::from(left.x()).max(i64::from(right.x()));
    let y0 = i64::from(left.y()).max(i64::from(right.y()));
    let x1 = (i64::from(left.x()) + i64::from(left.width()))
        .min(i64::from(right.x()) + i64::from(right.width()));
    let y1 = (i64::from(left.y()) + i64::from(left.height()))
        .min(i64::from(right.y()) + i64::from(right.height()));
    if x0 >= x1 || y0 >= y1 {
        return None;
    }
    SceneRect::new(
        i32::try_from(x0).ok()?,
        i32::try_from(y0).ok()?,
        u32::try_from(x1 - x0).ok()?,
        u32::try_from(y1 - y0).ok()?,
    )
}

fn logical_interval_to_pixels(
    start: i32,
    length: u32,
    logical_extent: u32,
    pixels: u32,
) -> (u32, u32) {
    let start = u64::try_from(start).unwrap_or_default();
    let end = start.saturating_add(u64::from(length));
    let scale = u64::from(pixels);
    let extent = u64::from(logical_extent);
    let pixel_start = start.saturating_mul(scale) / extent;
    let pixel_end = end.saturating_mul(scale).saturating_add(extent - 1) / extent;
    (
        u32::try_from(pixel_start.min(scale)).unwrap_or(pixels),
        u32::try_from(pixel_end.min(scale)).unwrap_or(pixels),
    )
}
