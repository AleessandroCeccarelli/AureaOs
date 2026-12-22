// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Raster snapshot builders shared by the Smithay output artwork presenters.

use aurea_desktop_api::appearance::{ColorScheme, SemanticColorRole};
use aurea_human_interfaces::{
    ElevationRole, MaterialRole, resolve_color, resolve_material, resolve_shadow,
};

use super::*;
use aurea_human_interfaces::localization::NotificationSettingsText;

fn color_scheme(theme: DesktopTheme) -> ColorScheme {
    match theme {
        DesktopTheme::Light => ColorScheme::Light,
        DesktopTheme::Dark => ColorScheme::Dark,
    }
}

fn semantic_rgb(theme: DesktopTheme, role: SemanticColorRole) -> [u8; 3] {
    let color = resolve_color(role, color_scheme(theme))
        .expect("canonical AureaOS semantic color token must resolve");
    [color.red, color.green, color.blue]
}

fn semantic_rgba(theme: DesktopTheme, role: SemanticColorRole) -> [u8; 4] {
    let color = resolve_color(role, color_scheme(theme))
        .expect("canonical AureaOS semantic color token must resolve");
    [color.red, color.green, color.blue, color.alpha]
}

fn material_rgba(theme: DesktopTheme, role: MaterialRole) -> [u8; 4] {
    let color = resolve_material(role, color_scheme(theme))
        .and_then(|material| material.fill)
        .expect("canonical AureaOS material fill must resolve");
    [color.red, color.green, color.blue, color.alpha]
}

pub(super) fn dock_surface_revision(
    surface: [u8; 3],
    border: [u8; 3],
    opacity: f32,
    radius_x: f32,
    radius_y: f32,
    width: u32,
    height: u32,
) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    use std::hash::{Hash, Hasher};
    surface.hash(&mut hasher);
    border.hash(&mut hasher);
    opacity.to_bits().hash(&mut hasher);
    radius_x.to_bits().hash(&mut hasher);
    radius_y.to_bits().hash(&mut hasher);
    width.hash(&mut hasher);
    height.hash(&mut hasher);
    hasher.finish()
}

/// Rasterizes a restrained rounded translucent Dock plate with a fine edge.
pub(super) fn dock_surface_snapshot(
    width: u32,
    height: u32,
    surface_rgb: [u8; 3],
    border_rgb: [u8; 3],
    opacity: f32,
    radius_x: f32,
    radius_y: f32,
) -> Result<ShmBufferSnapshot, String> {
    let width = usize::try_from(width).map_err(|_| "Dock width is not representable")?;
    let height = usize::try_from(height).map_err(|_| "Dock height is not representable")?;
    if width == 0 || height == 0 || width > 8192 || height > 1024 {
        return Err("Dock surface dimensions are outside the supported range".to_owned());
    }
    let alpha = opacity.clamp(0.0, 1.0);
    let radius_x = radius_x.clamp(0.0, width as f32 / 2.0);
    let radius_y = radius_y.clamp(0.0, height as f32 / 2.0);
    let mut pixels = vec![0_u8; width * height * 4];
    for y in 0..height {
        for x in 0..width {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let left = px < radius_x;
            let right = px > width as f32 - radius_x;
            let top = py < radius_y;
            // The Dock is an edge-to-edge bottom shelf: only its upper corners
            // are rounded. Its lower edge meets the display edge cleanly.
            let in_corner = (left || right) && top;
            let mut coverage = 1.0_f32;
            if in_corner && radius_x > 0.0 && radius_y > 0.0 {
                let cx = if left {
                    radius_x
                } else {
                    width as f32 - radius_x
                };
                let cy = radius_y;
                let dx = (px - cx) / radius_x;
                let dy = (py - cy) / radius_y;
                let distance = (dx * dx + dy * dy).sqrt();
                let pixel_scale = radius_x.min(radius_y);
                coverage = ((1.0 - distance) * pixel_scale + 0.5).clamp(0.0, 1.0);
            }
            if coverage <= 0.0 {
                continue;
            }
            let edge = x < 2 || y < 2 || x + 2 >= width || y + 2 >= height;
            let color = if edge { border_rgb } else { surface_rgb };
            let effective_alpha = alpha * coverage * if edge { 0.58 } else { 1.0 };
            let a = (effective_alpha * 255.0).round() as u8;
            let offset = (y * width + x) * 4;
            pixels[offset..offset + 4].copy_from_slice(&[
                (u16::from(color[0]) * u16::from(a) / 255) as u8,
                (u16::from(color[1]) * u16::from(a) / 255) as u8,
                (u16::from(color[2]) * u16::from(a) / 255) as u8,
                a,
            ]);
        }
    }
    ShmBufferSnapshot::from_rgba8(width as u32, height as u32, pixels)
        .map_err(|error| format!("AureaOS Dock surface is invalid: {error}"))
}

/// Resolves the canonical Acrylic fill and border, including the opaque
/// accessibility fallback. Floating shell surfaces must share this recipe.
pub(super) fn floating_panel_material(
    theme: DesktopTheme,
    reduced_transparency: bool,
) -> ([u8; 4], [u8; 4]) {
    let scheme = match theme {
        DesktopTheme::Light => ColorScheme::Light,
        DesktopTheme::Dark => ColorScheme::Dark,
    };
    let material = resolve_material(MaterialRole::FloatingAcrylic, scheme)
        .expect("canonical floating Acrylic material must resolve");
    let fill = if reduced_transparency {
        material.opaque_fallback.or(material.fill)
    } else {
        material.fill
    }
    .expect("canonical floating Acrylic fill must resolve");
    let mut border = material.border.unwrap_or(fill);
    if reduced_transparency {
        border.alpha = 255;
    }
    (
        [fill.red, fill.green, fill.blue, fill.alpha],
        [border.red, border.green, border.blue, border.alpha],
    )
}

/// Rasterizes the canonical floating-panel shadow with a soft Gaussian falloff.
/// The same semantic elevation and radius tokens are used by Launcher, Dock previews
/// and Dock Quick Settings; the transparent padding prevents clipping at panel edges.
pub(super) fn floating_panel_shadow_snapshot(
    width: u32,
    height: u32,
    radius_x: f32,
    radius_y: f32,
    theme: DesktopTheme,
) -> Result<ShmBufferSnapshot, String> {
    floating_elevation_shadow_snapshot(
        width,
        height,
        radius_x,
        radius_y,
        theme,
        ElevationRole::Strong,
    )
}

/// Uses a softer semantic elevation for individual preview cards than for
/// their containing floating panel.
pub(super) fn floating_card_shadow_snapshot(
    width: u32,
    height: u32,
    radius_x: f32,
    radius_y: f32,
    theme: DesktopTheme,
) -> Result<ShmBufferSnapshot, String> {
    floating_elevation_shadow_snapshot(
        width,
        height,
        radius_x,
        radius_y,
        theme,
        ElevationRole::Soft,
    )
}

fn floating_elevation_shadow_snapshot(
    width: u32,
    height: u32,
    radius_x: f32,
    radius_y: f32,
    theme: DesktopTheme,
    elevation: ElevationRole,
) -> Result<ShmBufferSnapshot, String> {
    const PADDING: usize = 48;
    let width =
        usize::try_from(width).map_err(|_| "Floating surface width is not representable")?;
    let height =
        usize::try_from(height).map_err(|_| "Floating surface height is not representable")?;
    if width == 0 || height == 0 || width > 4096 || height > 4096 {
        return Err(
            "Floating surface shadow dimensions are outside the supported range".to_owned(),
        );
    }
    let scheme = match theme {
        DesktopTheme::Light => ColorScheme::Light,
        DesktopTheme::Dark => ColorScheme::Dark,
    };
    let shadow = resolve_shadow(elevation, scheme)
        .expect("canonical floating-surface shadow token must resolve");
    let sigma = (shadow.blur_radius / 2.0).clamp(1.0, 24.0);
    let shape_left = PADDING as f32 + shadow.offset_x + shadow.spread_radius;
    let shape_top = PADDING as f32 + shadow.offset_y + shadow.spread_radius;
    let shape_width = width as f32 - 2.0 * shadow.spread_radius;
    let shape_height = height as f32 - 2.0 * shadow.spread_radius;
    let radius_x = radius_x.clamp(0.0, shape_width.max(0.0) / 2.0);
    let radius_y = radius_y.clamp(0.0, shape_height.max(0.0) / 2.0);
    let output_width = width + PADDING * 2;
    let output_height = height + PADDING * 2;
    let mut pixels = vec![0_u8; output_width * output_height * 4];
    let center_x = shape_left + shape_width / 2.0;
    let center_y = shape_top + shape_height / 2.0;
    let half_x = (shape_width / 2.0 - radius_x).max(0.0);
    let half_y = (shape_height / 2.0 - radius_y).max(0.0);
    let base_alpha = f32::from(shadow.color.alpha) / 255.0;
    for y in 0..output_height {
        for x in 0..output_width {
            let qx = ((x as f32 + 0.5) - center_x).abs() - half_x;
            let qy = ((y as f32 + 0.5) - center_y).abs() - half_y;
            let outside = qx.max(0.0).hypot(qy.max(0.0));
            let signed_distance = outside + qx.max(qy).min(0.0) - radius_x.min(radius_y);
            let distance = signed_distance.max(0.0);
            let alpha = (base_alpha * (-0.5 * (distance / sigma).powi(2)).exp()).clamp(0.0, 1.0);
            if alpha <= 0.001 {
                continue;
            }
            let a = (alpha * 255.0).round() as u8;
            let offset = (y * output_width + x) * 4;
            pixels[offset..offset + 4].copy_from_slice(&[
                (u16::from(shadow.color.red) * u16::from(a) / 255) as u8,
                (u16::from(shadow.color.green) * u16::from(a) / 255) as u8,
                (u16::from(shadow.color.blue) * u16::from(a) / 255) as u8,
                a,
            ]);
        }
    }
    ShmBufferSnapshot::from_rgba8(output_width as u32, output_height as u32, pixels)
        .map_err(|error| format!("Floating surface shadow snapshot is invalid: {error}"))
}

/// Builds a low-alpha neutral-blue accent sweep with soft transparent edges.
pub(super) fn fill_rounded_panel_rect(
    pixels: &mut [u8],
    left: usize,
    top: usize,
    right: usize,
    bottom: usize,
    radius: usize,
    color: [u8; 4],
) {
    if left >= right || top >= bottom {
        return;
    }
    let radius = radius.min((right - left) / 2).min((bottom - top) / 2);
    let radius_squared = (radius * radius) as i64;
    for y in top..bottom {
        for x in left..right {
            let nearest_x = if x < left + radius {
                left + radius
            } else if x >= right - radius {
                right - radius - 1
            } else {
                x
            };
            let nearest_y = if y < top + radius {
                top + radius
            } else if y >= bottom - radius {
                bottom - radius - 1
            } else {
                y
            };
            let dx = x as i64 - nearest_x as i64;
            let dy = y as i64 - nearest_y as i64;
            if dx * dx + dy * dy > radius_squared {
                continue;
            }
            let offset = (y * 256 + x) * 4;
            pixels[offset..offset + 4].copy_from_slice(&color);
        }
    }
}

pub(super) fn fill_panel_rect(
    pixels: &mut [u8],
    left: usize,
    top: usize,
    right: usize,
    bottom: usize,
    color: [u8; 4],
) {
    for y in top..bottom {
        for x in left..right {
            let offset = (y * 256 + x) * 4;
            pixels[offset..offset + 4].copy_from_slice(&color);
        }
    }
}

/// Creates a small premultiplied-alpha blue outline for selected desktop items.
pub(super) fn selection_outline_snapshot() -> Result<ShmBufferSnapshot, String> {
    const SIZE: usize = 64;
    const BORDER: usize = 3;
    const ALPHA: u8 = 144;
    // Premultiplied RGBA: every color component is bounded by alpha.
    const COLOR: [u8; 4] = [0, 68, 120, ALPHA];

    let mut pixels = vec![0_u8; SIZE * SIZE * 4];
    for y in 0..SIZE {
        for x in 0..SIZE {
            if x < BORDER || y < BORDER || x >= SIZE - BORDER || y >= SIZE - BORDER {
                let offset = (y * SIZE + x) * 4;
                pixels[offset..offset + 4].copy_from_slice(&COLOR);
            }
        }
    }

    ShmBufferSnapshot::from_rgba8(SIZE as u32, SIZE as u32, pixels)
        .map_err(|error| format!("AureaOS desktop selection artwork is invalid: {error}"))
}

/// Converts the shared global-logical context-menu bounds to one output's
/// transformed physical coordinates. Geometry is output-local and clipped
/// by the KMS target rather than assuming a single-monitor desktop origin.
pub(super) fn context_menu_geometry(
    menu: &aurea_desktop_api::desktop::DesktopContextMenuLayout,
    target: &RenderTarget,
) -> Option<((f64, f64), (i32, i32))> {
    use smithay::utils::Transform;

    let bounds = menu.placement().bounds();
    let origin = bounds.origin();
    let logical_origin = (origin.x, origin.y);
    let logical_size = (bounds.width(), bounds.height());

    let geometry = if let Some(scale) = target.fractional_scale() {
        crate::render::geometry::surface_geometry_with_fractional_scale(
            logical_origin,
            logical_size,
            1,
            Transform::Normal,
            target.logical_origin(),
            scale,
        )?
    } else {
        crate::render::geometry::surface_geometry(
            logical_origin,
            logical_size,
            1,
            Transform::Normal,
            target.logical_origin(),
            target.scale(),
        )?
    };

    let geometry = crate::render::geometry::transform_geometry_for_output(
        geometry,
        target.width(),
        target.height(),
        target.transform(),
    )?;

    Some((
        (geometry.x() as f64, geometry.y() as f64),
        (
            i32::try_from(geometry.width()).ok()?,
            i32::try_from(geometry.height()).ok()?,
        ),
    ))
}

mod clipboard_flyout;
mod notification_center;
mod notifications;
mod text_canvas;
mod launcher;
mod panels;
mod snap_assist;

pub(crate) use clipboard_flyout::*;
pub(crate) use notification_center::*;
pub(crate) use notifications::*;
pub(crate) use launcher::*;
pub(crate) use panels::*;
pub(crate) use snap_assist::*;
