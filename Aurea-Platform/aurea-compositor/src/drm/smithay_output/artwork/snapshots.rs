// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Raster snapshot builders shared by the Smithay output artwork presenters.

use aurea_desktop_api::appearance::{ColorScheme, SemanticColorRole};
use aurea_human_interfaces::{MaterialRole, resolve_color, resolve_material};

use super::*;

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

/// Builds a low-alpha neutral-blue accent sweep with soft transparent edges.
pub(super) fn workspace_transition_snapshot() -> Result<ShmBufferSnapshot, String> {
    const WIDTH: usize = 256;
    const HEIGHT: usize = 256;
    let mut pixels = vec![0_u8; WIDTH * HEIGHT * 4];
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let normalized = (x as f32 / (WIDTH - 1) as f32 - 0.5).abs() * 2.0;
            let edge = (1.0 - normalized).clamp(0.0, 1.0);
            let alpha = (edge * edge * 30.0).round() as u8;
            let offset = (y * WIDTH + x) * 4;
            let red = (116_u16 * u16::from(alpha) / 255) as u8;
            let green = (164_u16 * u16::from(alpha) / 255) as u8;
            let blue = (210_u16 * u16::from(alpha) / 255) as u8;
            pixels[offset..offset + 4].copy_from_slice(&[red, green, blue, alpha]);
        }
    }
    ShmBufferSnapshot::from_rgba8(WIDTH as u32, HEIGHT as u32, pixels)
        .map_err(|error| format!("AureaOS workspace transition artwork is invalid: {error}"))
}

/// Rasterizes a white seven-segment workspace digit on a subtle dark plate.
pub(super) fn workspace_number_snapshot(workspace: u8) -> Result<ShmBufferSnapshot, String> {
    const WIDTH: usize = 256;
    const HEIGHT: usize = 256;
    let mut pixels = vec![0_u8; WIDTH * HEIGHT * 4];
    for y in 18..238 {
        for x in 18..238 {
            let edge = x < 22 || y < 22 || x >= 234 || y >= 234;
            let alpha = if edge { 184 } else { 160 };
            let offset = (y * WIDTH + x) * 4;
            pixels[offset..offset + 4].copy_from_slice(&[12, 18, 28, alpha]);
        }
    }

    let segments: [[bool; 7]; 5] = [
        [true, true, true, true, true, true, false],
        [false, true, true, false, false, false, false],
        [true, true, false, true, true, false, true],
        [true, true, true, true, false, false, true],
        [false, true, true, false, false, true, true],
    ];
    let active = segments.get(usize::from(workspace)).ok_or_else(|| {
        format!("Workspace OSD received unsupported workspace number {workspace}")
    })?;
    let bars = [
        (80, 46, 176, 62),
        (168, 58, 184, 124),
        (168, 132, 184, 198),
        (80, 194, 176, 210),
        (72, 132, 88, 198),
        (72, 58, 88, 124),
        (80, 120, 176, 136),
    ];
    for (enabled, (left, top, right, bottom)) in active.iter().zip(bars) {
        if !enabled {
            continue;
        }
        for y in top..bottom {
            for x in left..right {
                let offset = (y * WIDTH + x) * 4;
                pixels[offset..offset + 4].copy_from_slice(&[255, 255, 255, 255]);
            }
        }
    }
    ShmBufferSnapshot::from_rgba8(WIDTH as u32, HEIGHT as u32, pixels)
        .map_err(|error| format!("AureaOS workspace OSD is invalid: {error}"))
}

/// Renders a Fluent Snap Group badge with a rounded material plate,
/// overlapping-window glyph and a readable member count.
pub(super) fn snap_group_badge_snapshot(
    member_count: usize,
    theme: DesktopTheme,
) -> Result<ShmBufferSnapshot, String> {
    const WIDTH: usize = 64;
    const HEIGHT: usize = 30;
    const RADIUS: f32 = 9.0;
    let accent = semantic_rgb(theme, SemanticColorRole::PrimaryAccent);
    let foreground = semantic_rgb(theme, SemanticColorRole::TextOnAccent);
    let mut pixels = vec![0_u8; WIDTH * HEIGHT * 4];

    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let cx = px.clamp(RADIUS, WIDTH as f32 - RADIUS);
            let cy = py.clamp(RADIUS, HEIGHT as f32 - RADIUS);
            let distance = ((px - cx).powi(2) + (py - cy).powi(2)).sqrt();
            let coverage = (RADIUS + 0.5 - distance).clamp(0.0, 1.0);
            if coverage <= 0.0 {
                continue;
            }
            let edge = x <= 1 || y <= 1 || x + 2 >= WIDTH || y + 2 >= HEIGHT;
            let alpha = (coverage * if edge { 218.0 } else { 242.0 }).round() as u8;
            let offset = (y * WIDTH + x) * 4;
            pixels[offset..offset + 4].copy_from_slice(&[
                (u16::from(accent[0]) * u16::from(alpha) / 255) as u8,
                (u16::from(accent[1]) * u16::from(alpha) / 255) as u8,
                (u16::from(accent[2]) * u16::from(alpha) / 255) as u8,
                alpha,
            ]);
        }
    }

    // Two offset Fluent window outlines make the badge read as a group.
    for (left, top, right, bottom) in [(9_usize, 8_usize, 24_usize, 21_usize), (13, 5, 28, 18)] {
        for x in left..right {
            for y in [top, bottom - 1] {
                let offset = (y * WIDTH + x) * 4;
                pixels[offset..offset + 4].copy_from_slice(&[
                    (u16::from(foreground[0]) * 230 / 255) as u8,
                    (u16::from(foreground[1]) * 230 / 255) as u8,
                    (u16::from(foreground[2]) * 230 / 255) as u8,
                    230,
                ]);
            }
        }
        for y in top..bottom {
            for x in [left, right - 1] {
                let offset = (y * WIDTH + x) * 4;
                pixels[offset..offset + 4].copy_from_slice(&[
                    (u16::from(foreground[0]) * 230 / 255) as u8,
                    (u16::from(foreground[1]) * 230 / 255) as u8,
                    (u16::from(foreground[2]) * 230 / 255) as u8,
                    230,
                ]);
            }
        }
    }

    let count = member_count.min(99).to_string();
    draw_ui_text(&mut pixels, WIDTH, HEIGHT, &count, 48, 19, 12.0, foreground)?;
    ShmBufferSnapshot::from_rgba8(WIDTH as u32, HEIGHT as u32, pixels)
        .map_err(|error| format!("AureaOS Snap group badge is invalid: {error}"))
}

pub(super) fn snap_assist_preview_revision(candidate_id: &str, revision: u64) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    candidate_id.hash(&mut hasher);
    revision.hash(&mut hasher);
    hasher.finish()
}

pub(super) fn title_revision(title: &str, index: usize) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    title.hash(&mut hasher);
    index.hash(&mut hasher);
    hasher.finish()
}

/// Rasterizes a compact, transparent Snap Bar caption using semantic theme colors.
pub(super) fn snap_bar_label_snapshot(
    label: &str,
    selected: bool,
    theme: DesktopTheme,
) -> Result<ShmBufferSnapshot, String> {
    const WIDTH: usize = 320;
    const HEIGHT: usize = 36;
    let mut pixels = vec![0_u8; WIDTH * HEIGHT * 4];
    let foreground = if selected {
        semantic_rgb(theme, SemanticColorRole::TextOnAccent)
    } else {
        semantic_rgb(theme, SemanticColorRole::PrimaryText)
    };
    draw_ui_text(&mut pixels, WIDTH, HEIGHT, label, 12, 23, 12.0, foreground)?;
    ShmBufferSnapshot::from_rgba8(WIDTH as u32, HEIGHT as u32, pixels)
        .map_err(|error| format!("AureaOS Snap Bar label artwork is invalid: {error}"))
}

/// Renders the localized instruction surface shown while Snap Assist is active.
pub(super) fn snap_assist_guidance_snapshot(
    theme: DesktopTheme,
    locale: aurea_human_interfaces::localization::Locale,
) -> Result<ShmBufferSnapshot, String> {
    const WIDTH: usize = 520;
    const HEIGHT: usize = 72;
    const RADIUS: usize = 12;
    let surface = semantic_rgb(theme, SemanticColorRole::ElevatedSurface);
    let border = semantic_rgb(theme, SemanticColorRole::SubtleBorder);
    let accent = semantic_rgb(theme, SemanticColorRole::PrimaryAccent);
    let primary = semantic_rgb(theme, SemanticColorRole::PrimaryText);
    let secondary = semantic_rgb(theme, SemanticColorRole::SecondaryText);
    let mut pixels = vec![0_u8; WIDTH * HEIGHT * 4];

    // Rounded shadow and glass-like surface, matching the floating Snap Layout picker.
    for y in 2..HEIGHT {
        for x in 2..WIDTH - 2 {
            let nx = x.clamp(RADIUS + 2, WIDTH - RADIUS - 3);
            let ny = y.clamp(RADIUS + 2, HEIGHT - RADIUS - 3);
            let dx = x as i32 - nx as i32;
            let dy = y as i32 - ny as i32;
            if dx * dx + dy * dy > (RADIUS * RADIUS) as i32 {
                continue;
            }
            let edge = x <= RADIUS + 2
                || x >= WIDTH - RADIUS - 3
                || y <= RADIUS + 2
                || y >= HEIGHT - RADIUS - 3;
            let offset = (y * WIDTH + x) * 4;
            if y < 5 {
                pixels[offset..offset + 4].copy_from_slice(&[0, 0, 0, 30]);
            } else {
                let color = if edge { border } else { surface };
                let alpha = if edge { 220 } else { 238 };
                pixels[offset..offset + 4].copy_from_slice(&[color[0], color[1], color[2], alpha]);
            }
        }
    }

    // A slim accent rail gives the instruction a clear anchor without turning
    // the overlay into another opaque application window.
    for y in 20..52 {
        let offset = (y * WIDTH + 18) * 4;
        pixels[offset..offset + 4].copy_from_slice(&[accent[0], accent[1], accent[2], 255]);
    }
    draw_ui_text(
        &mut pixels,
        WIDTH,
        HEIGHT,
        SettingsText::SnapAssistTitle.resolve(locale),
        32,
        31,
        13.0,
        primary,
    )?;
    draw_ui_text(
        &mut pixels,
        WIDTH,
        HEIGHT,
        SettingsText::SnapAssistHint.resolve(locale),
        32,
        51,
        8.0,
        secondary,
    )?;

    ShmBufferSnapshot::from_rgba8(WIDTH as u32, HEIGHT as u32, pixels)
        .map_err(|error| format!("AureaOS Snap Assist guidance artwork is invalid: {error}"))
}

/// Rasterizes a compact Fluent-style title plate for one Snap Assist candidate.
pub(super) fn snap_assist_title_snapshot(
    title: &str,
    selected: bool,
    theme: DesktopTheme,
) -> Result<ShmBufferSnapshot, String> {
    const WIDTH: usize = 320;
    const HEIGHT: usize = 36;
    let mut pixels = vec![0_u8; WIDTH * HEIGHT * 4];
    // Resolve both states from the shared appearance contract so Snap Assist
    // remains legible and coherent in light and dark desktop themes.
    let background = if selected {
        semantic_rgb(theme, SemanticColorRole::PrimaryAccent)
    } else {
        semantic_rgb(theme, SemanticColorRole::ElevatedSurface)
    };
    let foreground = if selected {
        semantic_rgb(theme, SemanticColorRole::TextOnAccent)
    } else {
        semantic_rgb(theme, SemanticColorRole::PrimaryText)
    };
    let marker_color = if selected {
        semantic_rgb(theme, SemanticColorRole::TextOnAccent)
    } else {
        semantic_rgb(theme, SemanticColorRole::PrimaryAccent)
    };
    let marker_cutout = semantic_rgb(theme, SemanticColorRole::PrimaryAccent);
    let (fill_alpha, edge_alpha) = if selected { (244, 255) } else { (224, 240) };
    // Rounded title plates echo the floating Snap Layout cards. Transparent
    // corners preserve the live desktop instead of producing hard rectangles.
    const RADIUS: usize = 7;
    let radius_squared = (RADIUS * RADIUS) as i64;
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let nearest_x = if x < RADIUS {
                RADIUS
            } else if x >= WIDTH - RADIUS {
                WIDTH - RADIUS - 1
            } else {
                x
            };
            let nearest_y = if y < RADIUS {
                RADIUS
            } else if y >= HEIGHT - RADIUS {
                HEIGHT - RADIUS - 1
            } else {
                y
            };
            let dx = x as i64 - nearest_x as i64;
            let dy = y as i64 - nearest_y as i64;
            if dx * dx + dy * dy > radius_squared {
                continue;
            }
            let alpha = if y < 1 || y + 1 == HEIGHT {
                edge_alpha
            } else {
                fill_alpha
            };
            let offset = (y * WIDTH + x) * 4;
            // A restrained vertical tint gives the title plate a little
            // material depth while keeping selected and idle states calm.
            let highlight = if selected { 12_i16 } else { 7_i16 };
            let shade = highlight * (HEIGHT.saturating_sub(y) as i16) / HEIGHT as i16;
            let color = background.map(|channel| (i16::from(channel) + shade).clamp(0, 255) as u8);
            pixels[offset..offset + 4].copy_from_slice(&[color[0], color[1], color[2], alpha]);
        }
    }
    if selected {
        // A fine upper highlight and a restrained leading accent give the
        // focused title plate a layered Fluent finish without adding bulk.
        for x in RADIUS..(WIDTH - RADIUS) {
            let alpha = if !(RADIUS + 28..=WIDTH - RADIUS - 28).contains(&x) {
                112
            } else {
                176
            };
            for y in 1..3 {
                let offset = (y * WIDTH + x) * 4;
                pixels[offset..offset + 4].copy_from_slice(&[
                    foreground[0],
                    foreground[1],
                    foreground[2],
                    alpha,
                ]);
            }
        }
        for y in (RADIUS + 2)..(HEIGHT - RADIUS - 2) {
            let offset = (y * WIDTH + 2) * 4;
            pixels[offset..offset + 4].copy_from_slice(&[
                foreground[0],
                foreground[1],
                foreground[2],
                232,
            ]);
        }
    }
    // A compact Fluent selection marker makes keyboard/pointer focus
    // recognizable without relying on the background color alone.
    let text_left = if selected {
        let center = (10_i32, 18_i32);
        for y in 13..23 {
            for x in 5..15 {
                let dx = x - center.0;
                let dy = y - center.1;
                if dx * dx + dy * dy <= 25 {
                    let offset = (y as usize * WIDTH + x as usize) * 4;
                    pixels[offset..offset + 4].copy_from_slice(&[
                        marker_color[0],
                        marker_color[1],
                        marker_color[2],
                        255,
                    ]);
                }
            }
        }
        // Cut a small Fluent check into the selection dot so the active
        // candidate is identifiable by shape as well as color.
        for (x, y) in [
            (7_usize, 18_usize),
            (8, 19),
            (9, 20),
            (10, 19),
            (11, 18),
            (12, 17),
        ] {
            let offset = (y * WIDTH + x) * 4;
            pixels[offset..offset + 4].copy_from_slice(&[
                marker_cutout[0],
                marker_cutout[1],
                marker_cutout[2],
                255,
            ]);
        }
        22
    } else {
        12
    };
    let label = if title.chars().count() > 38 {
        let shortened = title.chars().take(35).collect::<String>();
        format!("{shortened}…")
    } else {
        title.to_owned()
    };
    draw_ui_text(
        &mut pixels,
        WIDTH,
        HEIGHT,
        &label,
        text_left,
        23,
        12.0,
        foreground,
    )?;
    ShmBufferSnapshot::from_rgba8(WIDTH as u32, HEIGHT as u32, pixels)
        .map_err(|error| format!("AureaOS Snap Assist title artwork is invalid: {error}"))
}

/// Rasterizes a theme-aware rounded backing plate for a Snap Assist thumbnail.
/// Draws only the animated focus outline; card contents remain untouched beneath it.
pub(super) fn snap_assist_focus_ring_snapshot(
    width: u32,
    height: u32,
    theme: DesktopTheme,
) -> Result<ShmBufferSnapshot, String> {
    let width =
        usize::try_from(width).map_err(|_| "Snap Assist focus width is not representable")?;
    let height =
        usize::try_from(height).map_err(|_| "Snap Assist focus height is not representable")?;
    if width < 16 || height < 16 || width > 512 || height > 256 {
        return Err("Snap Assist focus dimensions are outside the supported range".to_owned());
    }
    let accent = semantic_rgb(theme, SemanticColorRole::PrimaryAccent);
    let mut pixels = vec![0_u8; width * height * 4];
    let radius = 10_usize;
    for y in 1..height.saturating_sub(1) {
        for x in 1..width.saturating_sub(1) {
            let edge = x.min(width - 1 - x).min(y).min(height - 1 - y);
            let alpha = match edge {
                1 => 92_u8,
                2 => 58_u8,
                3 => 28_u8,
                _ => continue,
            };
            let nearest_x = x.clamp(radius, width - radius - 1);
            let nearest_y = y.clamp(radius, height - radius - 1);
            let dx = x as i64 - nearest_x as i64;
            let dy = y as i64 - nearest_y as i64;
            if dx * dx + dy * dy > (radius * radius) as i64 {
                continue;
            }
            let offset = (y * width + x) * 4;
            pixels[offset..offset + 4].copy_from_slice(&[
                (u16::from(accent[0]) * u16::from(alpha) / 255) as u8,
                (u16::from(accent[1]) * u16::from(alpha) / 255) as u8,
                (u16::from(accent[2]) * u16::from(alpha) / 255) as u8,
                alpha,
            ]);
        }
    }
    ShmBufferSnapshot::from_rgba8(width as u32, height as u32, pixels)
        .map_err(|error| format!("AureaOS Snap Assist focus ring is invalid: {error}"))
}

pub(super) fn snap_assist_thumbnail_frame_snapshot(
    width: u32,
    height: u32,
    theme: DesktopTheme,
    selected: bool,
) -> Result<ShmBufferSnapshot, String> {
    let width =
        usize::try_from(width).map_err(|_| "Snap Assist frame width is not representable")?;
    let height =
        usize::try_from(height).map_err(|_| "Snap Assist frame height is not representable")?;
    if width < 16 || height < 16 || width > 512 || height > 256 {
        return Err("Snap Assist frame dimensions are outside the supported range".to_owned());
    }
    let surface = semantic_rgb(theme, SemanticColorRole::ElevatedSurface);
    let border = semantic_rgb(
        theme,
        if selected {
            SemanticColorRole::PrimaryAccent
        } else {
            SemanticColorRole::SubtleBorder
        },
    );
    let highlight = semantic_rgb(
        theme,
        if selected {
            SemanticColorRole::TextOnAccent
        } else {
            SemanticColorRole::PrimaryText
        },
    );
    let mut pixels = vec![0_u8; width * height * 4];

    // A soft, offset silhouette gives each preview separation from bright
    // wallpaper without introducing a heavy opaque card.
    let shadow_left = 2_usize;
    let shadow_top = 3_usize;
    let shadow_right = width.saturating_sub(2);
    let shadow_bottom = height.saturating_sub(1);
    let shadow_radius = 10_usize;
    for y in shadow_top..shadow_bottom {
        for x in shadow_left..shadow_right {
            let nearest_x = if x < shadow_left + shadow_radius {
                shadow_left + shadow_radius
            } else if x >= shadow_right.saturating_sub(shadow_radius) {
                shadow_right.saturating_sub(shadow_radius + 1)
            } else {
                x
            };
            let nearest_y = if y < shadow_top + shadow_radius {
                shadow_top + shadow_radius
            } else if y >= shadow_bottom.saturating_sub(shadow_radius) {
                shadow_bottom.saturating_sub(shadow_radius + 1)
            } else {
                y
            };
            let dx = x as i64 - nearest_x as i64;
            let dy = y as i64 - nearest_y as i64;
            if dx * dx + dy * dy > (shadow_radius * shadow_radius) as i64 {
                continue;
            }
            let distance_to_edge = (x - shadow_left)
                .min(shadow_right - 1 - x)
                .min(y - shadow_top)
                .min(shadow_bottom - 1 - y);
            let alpha = if distance_to_edge <= 1 {
                54_u8
            } else if distance_to_edge <= 3 {
                34_u8
            } else {
                18_u8
            };
            let offset = (y * width + x) * 4;
            pixels[offset..offset + 4].copy_from_slice(&[0, 0, 0, alpha]);
        }
    }

    // The active card receives a soft accent halo outside its plate and
    // a crisp inner keyline. This keeps focus legible over both bright and
    // dark desktop content without turning the entire thumbnail into a slab.
    if selected {
        let accent = semantic_rgb(theme, SemanticColorRole::PrimaryAccent);
        for y in 1..height.saturating_sub(1) {
            for x in 1..width.saturating_sub(1) {
                let edge_distance = x.min(width - 1 - x).min(y).min(height - 1 - y);
                let alpha = match edge_distance {
                    1 => 54_u8,
                    2 => 34_u8,
                    _ => continue,
                };
                let offset = (y * width + x) * 4;
                pixels[offset..offset + 4].copy_from_slice(&[
                    (u16::from(accent[0]) * u16::from(alpha) / 255) as u8,
                    (u16::from(accent[1]) * u16::from(alpha) / 255) as u8,
                    (u16::from(accent[2]) * u16::from(alpha) / 255) as u8,
                    alpha,
                ]);
            }
        }
    }

    // The visible plate is inset from the shadow and keeps the shared theme
    // surface, subtle border and restrained Fluent top reflection.
    let inset = 4_usize;
    let plate_width = width - inset * 2;
    let plate_height = height - inset * 2;
    let radius = 8_usize.min(plate_width / 2).min(plate_height / 2);
    let radius_squared = (radius * radius) as i64;
    for local_y in 0..plate_height {
        for local_x in 0..plate_width {
            let nearest_x = if local_x < radius {
                radius
            } else if local_x >= plate_width - radius {
                plate_width - radius - 1
            } else {
                local_x
            };
            let nearest_y = if local_y < radius {
                radius
            } else if local_y >= plate_height - radius {
                plate_height - radius - 1
            } else {
                local_y
            };
            let dx = local_x as i64 - nearest_x as i64;
            let dy = local_y as i64 - nearest_y as i64;
            if dx * dx + dy * dy > radius_squared {
                continue;
            }
            let x = local_x + inset;
            let y = local_y + inset;
            let edge = local_x < 2
                || local_y < 2
                || local_x + 2 >= plate_width
                || local_y + 2 >= plate_height;
            let top_glint = local_y == 2 && local_x >= radius && local_x + radius < plate_width;
            let color = if top_glint {
                highlight
            } else if edge {
                border
            } else {
                surface
            };
            let alpha = if top_glint {
                144_u8
            } else if edge && selected {
                248_u8
            } else if edge {
                216_u8
            } else {
                232_u8
            };
            let offset = (y * width + x) * 4;
            pixels[offset..offset + 4].copy_from_slice(&[
                (u16::from(color[0]) * u16::from(alpha) / 255) as u8,
                (u16::from(color[1]) * u16::from(alpha) / 255) as u8,
                (u16::from(color[2]) * u16::from(alpha) / 255) as u8,
                alpha,
            ]);
        }
    }
    if selected {
        // A second fine keyline sits just inside the selected plate. It gives
        // the focused card a stable silhouette even when its preview is busy.
        let accent = semantic_rgb(theme, SemanticColorRole::PrimaryAccent);
        let line = 6_usize;
        if width > line * 2 && height > line * 2 {
            for y in line..height - line {
                for x in line..width - line {
                    if x != line && x != width - line - 1 && y != line && y != height - line - 1 {
                        continue;
                    }
                    let offset = (y * width + x) * 4;
                    pixels[offset..offset + 4]
                        .copy_from_slice(&[accent[0], accent[1], accent[2], 220]);
                }
            }
        }
    }
    ShmBufferSnapshot::from_rgba8(width as u32, height as u32, pixels)
        .map_err(|error| format!("AureaOS Snap Assist thumbnail frame is invalid: {error}"))
}

/// Builds a full-output translucent black layer using premultiplied RGBA.
pub(super) fn panel_dimmer_snapshot() -> Result<ShmBufferSnapshot, String> {
    const SIZE: usize = 256;
    const ALPHA: u8 = 112;
    let mut pixels = vec![0_u8; SIZE * SIZE * 4];
    let (pixel_chunks, remainder) = pixels.as_chunks_mut::<4>();
    debug_assert!(remainder.is_empty());
    for pixel in pixel_chunks {
        *pixel = [0, 0, 0, ALPHA];
    }
    ShmBufferSnapshot::from_rgba8(SIZE as u32, SIZE as u32, pixels)
        .map_err(|error| format!("AureaOS panel dimmer is invalid: {error}"))
}

pub(super) fn context_menu_labels_key(
    menu: &aurea_desktop_api::desktop::DesktopContextMenuLayout,
    theme: DesktopTheme,
    locale: Locale,
) -> DesktopIconTextureKey {
    use std::hash::{Hash, Hasher};

    let bounds = menu.placement().bounds();
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    locale.language_tag().hash(&mut hasher);
    match theme {
        DesktopTheme::Light => 1_u8,
        DesktopTheme::Dark => 2_u8,
    }
    .hash(&mut hasher);
    bounds.width().hash(&mut hasher);
    bounds.height().hash(&mut hasher);
    for item in menu.items() {
        item.command().hash(&mut hasher);
        item.is_enabled().hash(&mut hasher);
        item.region().hash(&mut hasher);
        let row = item.bounds();
        row.origin().x.hash(&mut hasher);
        row.origin().y.hash(&mut hasher);
        row.width().hash(&mut hasher);
        row.height().hash(&mut hasher);
    }
    DesktopIconTextureKey {
        asset_id: "system:context-menu-localized-labels",
        revision: hasher.finish(),
        pixel_size: bounds.width(),
    }
}

pub(super) fn context_menu_labels_snapshot(
    menu: &aurea_desktop_api::desktop::DesktopContextMenuLayout,
    theme: DesktopTheme,
    locale: Locale,
) -> Result<ShmBufferSnapshot, String> {
    use aurea_desktop_api::desktop::DesktopContextMenuRegion;

    let bounds = menu.placement().bounds();
    let width =
        usize::try_from(bounds.width()).map_err(|_| "Context menu width is not representable")?;
    let height =
        usize::try_from(bounds.height()).map_err(|_| "Context menu height is not representable")?;
    if width == 0 || height == 0 || width > 2048 || height > 4096 {
        return Err(
            "Context menu label surface dimensions are outside the supported range".to_owned(),
        );
    }

    let foreground = semantic_rgb(theme, SemanticColorRole::PrimaryText);
    let mut pixels = vec![0_u8; width * height * 4];
    let origin = bounds.origin();
    for item in menu.items() {
        // The primary command strip is intentionally icon-led, like a compact
        // command bar. Secondary rows always pair the semantic glyph with text.
        if matches!(item.region(), DesktopContextMenuRegion::Primary) {
            continue;
        }
        let presentation = aurea_human_interfaces::MenuCommandPresentation::new(item.command());
        let label = presentation.label(locale);
        let row = item.bounds();
        let row_origin = row.origin();
        let x = 48;
        let baseline = usize::try_from(row_origin.y.saturating_sub(origin.y))
            .unwrap_or(0)
            .saturating_add(24)
            .min(height.saturating_sub(1)) as i32;
        draw_ui_text(
            &mut pixels,
            width,
            height,
            label,
            x,
            baseline,
            14.0,
            if item.is_enabled() {
                foreground
            } else {
                semantic_rgb(theme, SemanticColorRole::SecondaryText)
            },
        )?;
    }
    ShmBufferSnapshot::from_rgba8(width as u32, height as u32, pixels)
        .map_err(|error| format!("AureaOS localized context-menu labels are invalid: {error}"))
}

pub(super) fn launcher_power_label_key(
    action: PowerAction,
    theme: DesktopTheme,
    locale: Locale,
) -> DesktopIconTextureKey {
    let action_name = match action {
        PowerAction::Shutdown => "shutdown",
        PowerAction::Restart => "restart",
        PowerAction::Suspend => "suspend",
    };
    let theme_name = match theme {
        DesktopTheme::Light => "light",
        DesktopTheme::Dark => "dark",
    };
    let revision = locale.language_tag().bytes().fold(0_u64, |hash, byte| {
        hash.wrapping_mul(31).wrapping_add(u64::from(byte))
    });
    let asset_id = match (action_name, theme_name) {
        ("shutdown", "light") => "system:launcher-power-label:shutdown:light",
        ("shutdown", "dark") => "system:launcher-power-label:shutdown:dark",
        ("restart", "light") => "system:launcher-power-label:restart:light",
        ("restart", "dark") => "system:launcher-power-label:restart:dark",
        ("suspend", "light") => "system:launcher-power-label:suspend:light",
        ("suspend", "dark") => "system:launcher-power-label:suspend:dark",
        _ => unreachable!("power action and theme mapping is exhaustive"),
    };
    DesktopIconTextureKey {
        asset_id,
        revision,
        pixel_size: 96,
    }
}

pub(super) fn launcher_power_label_snapshot(
    action: PowerAction,
    theme: DesktopTheme,
    locale: Locale,
) -> Result<ShmBufferSnapshot, String> {
    const SIZE: usize = 96;
    let label = match action {
        PowerAction::Shutdown => SettingsText::PowerShutdown.resolve(locale),
        PowerAction::Restart => SettingsText::PowerRestart.resolve(locale),
        PowerAction::Suspend => SettingsText::PowerSuspend.resolve(locale),
    };
    let foreground = semantic_rgb(theme, SemanticColorRole::PrimaryText);
    let mut pixels = vec![0_u8; SIZE * SIZE * 4];
    let estimated_width = (label.chars().count() as i32 * 7).min(SIZE as i32);
    let origin_x = ((SIZE as i32 - estimated_width) / 2).max(0);
    draw_ui_text(
        &mut pixels,
        SIZE,
        SIZE,
        label,
        origin_x,
        82,
        11.0,
        foreground,
    )?;
    ShmBufferSnapshot::from_rgba8(SIZE as u32, SIZE as u32, pixels)
        .map_err(|error| format!("AureaOS Launcher power label is invalid: {error}"))
}

/// Builds a neutral panel plate. Real application thumbnails are supplied
/// separately from committed Wayland SHM snapshots.
#[expect(
    clippy::too_many_arguments,
    reason = "The snapshot compositor receives independent, immutable presentation inputs; keeping them explicit avoids coupling the artwork renderer to mutable compositor state."
)]
fn settings_section_presentation(
    section: aurea_desktop_api::desktop_interaction::SettingsSection,
    locale: Locale,
) -> (usize, &'static str) {
    use aurea_desktop_api::desktop_interaction::SettingsSection as Section;
    let (index, label) = match section {
        Section::General => (0, SettingsText::General),
        Section::Appearance => (1, SettingsText::Appearance),
        Section::DisplayVideo => (2, SettingsText::DisplayVideo),
        Section::Network => (3, SettingsText::Network),
        Section::BluetoothDevices => (4, SettingsText::BluetoothDevices),
        Section::Sound => (5, SettingsText::Sound),
        Section::Power => (6, SettingsText::Power),
        Section::KeyboardMouseTouchpad => (7, SettingsText::KeyboardMouseTouchpad),
        Section::WindowManagement => (8, SettingsText::WindowManagement),
        Section::PrivacySecurity => (9, SettingsText::PrivacySecurity),
        Section::Accessibility => (10, SettingsText::Accessibility),
        Section::About => (11, SettingsText::About),
    };
    (index, label.resolve(locale))
}

/// Full-resolution native Settings canvas. Kept separate from the compact
/// overview artwork so the Settings surface can grow without changing the
/// pixel geometry of unrelated desktop panels.
fn system_settings_snapshot(
    theme: DesktopTheme,
    section: aurea_desktop_api::desktop_interaction::SettingsSection,
    locale: Locale,
) -> Result<ShmBufferSnapshot, String> {
    const WIDTH: usize = 960;
    const HEIGHT: usize = 600;
    const SIDEBAR: usize = 276;
    let background = material_rgba(theme, MaterialRole::WindowMica);
    let primary = semantic_rgb(theme, SemanticColorRole::PrimaryText);
    let secondary = semantic_rgb(theme, SemanticColorRole::SecondaryText);
    let border = semantic_rgba(theme, SemanticColorRole::SubtleBorder);
    let panel = semantic_rgba(theme, SemanticColorRole::PanelSurface);
    let elevated = semantic_rgba(theme, SemanticColorRole::ElevatedSurface);
    let accent = semantic_rgba(theme, SemanticColorRole::PrimaryAccent);
    let mut pixels = vec![0_u8; WIDTH * HEIGHT * 4];

    let (chunks, remainder) = pixels.as_chunks_mut::<4>();
    debug_assert!(remainder.is_empty());
    for pixel in chunks { *pixel = background; }

    // Persistent macOS-inspired navigation rail, rendered with AureaOS
    // Fluent spacing, Mica material and semantic accent tokens.
    fill_rounded_panel_rect(&mut pixels, 12, 12, WIDTH - 12, HEIGHT - 12, 20, border);
    fill_rounded_panel_rect(&mut pixels, 14, 14, WIDTH - 14, HEIGHT - 14, 18, background);
    fill_rounded_panel_rect(&mut pixels, 18, 18, SIDEBAR, HEIGHT - 18, 14, panel);
    fill_panel_rect(&mut pixels, SIDEBAR, 18, SIDEBAR + 2, HEIGHT - 18, border);

    draw_ui_text(&mut pixels, WIDTH, HEIGHT, "AureaOS", 42, 58, 18.0, primary)?;
    draw_ui_text(&mut pixels, WIDTH, HEIGHT, SettingsText::General.resolve(locale), 42, 104, 11.0, secondary)?;

    let categories = [
        SettingsText::General, SettingsText::Appearance, SettingsText::DisplayVideo,
        SettingsText::Network, SettingsText::BluetoothDevices, SettingsText::Sound,
        SettingsText::Power, SettingsText::KeyboardMouseTouchpad,
        SettingsText::WindowManagement, SettingsText::PrivacySecurity,
        SettingsText::Accessibility, SettingsText::About,
    ];
    let (selected, title) = settings_section_presentation(section, locale);
    let row_top = 132usize;
    let row_height = 32usize;
    for (index, label) in categories.iter().enumerate() {
        let top = row_top + index * row_height;
        if index == selected {
            fill_rounded_panel_rect(
                &mut pixels, 30, top - 20, SIDEBAR - 20, top + 8, 8,
                [accent[0], accent[1], accent[2], 72],
            );
            fill_rounded_panel_rect(
                &mut pixels, 30, top - 16, 33, top + 4, 2, accent,
            );
        }
        draw_ui_text(
            &mut pixels, WIDTH, HEIGHT, label.resolve(locale),
            48, top, 10.0, if index == selected { primary } else { secondary },
        )?;
    }

    // Main page header and search affordance.
    draw_ui_text(&mut pixels, WIDTH, HEIGHT, title, 324, 76, 25.0, primary)?;
    fill_rounded_panel_rect(&mut pixels, 324, 104, 916, 146, 10, border);
    fill_rounded_panel_rect(&mut pixels, 326, 106, 914, 144, 9, elevated);
    draw_ui_text(&mut pixels, WIDTH, HEIGHT, "⌕", 346, 132, 16.0, secondary)?;
    fill_rounded_panel_rect(&mut pixels, 378, 126, 660, 128, 1, border);

    // Page content is deliberately neutral until each service module
    // contributes its own typed state and real controls.
    fill_rounded_panel_rect(&mut pixels, 324, 170, 916, 310, 12, border);
    fill_rounded_panel_rect(&mut pixels, 326, 172, 914, 308, 11, elevated);
    fill_rounded_panel_rect(&mut pixels, 354, 204, 430, 210, 2, accent);
    fill_rounded_panel_rect(&mut pixels, 354, 232, 850, 236, 2, border);
    fill_rounded_panel_rect(&mut pixels, 354, 254, 790, 258, 2, border);
    fill_rounded_panel_rect(&mut pixels, 354, 276, 720, 280, 2, border);

    for (left, top, right, bottom) in [
        (324, 338, 510, 470), (526, 338, 712, 470), (728, 338, 916, 470),
    ] {
        fill_rounded_panel_rect(&mut pixels, left, top + 4, right, bottom + 4, 10, border);
        fill_rounded_panel_rect(&mut pixels, left + 2, top, right - 2, bottom, 9, elevated);
        fill_rounded_panel_rect(&mut pixels, left + 22, top + 28, right - 24, top + 32, 2, border);
        fill_rounded_panel_rect(&mut pixels, left + 22, top + 52, right - 42, top + 56, 2, border);
        fill_rounded_panel_rect(&mut pixels, left + 22, top + 76, right - 60, top + 80, 2, border);
    }
    draw_ui_text(&mut pixels, WIDTH, HEIGHT, "AureaOS", 324, 536, 10.0, secondary)?;

    ShmBufferSnapshot::from_rgba8(WIDTH as u32, HEIGHT as u32, pixels)
        .map_err(|error| format!("AureaOS System Settings artwork is invalid: {error}"))
}

pub(super) fn overview_panel_snapshot(
    panel: DesktopPanelKind,
    power_confirmation: Option<
        aurea_desktop_api::desktop_interaction::PowerConfirmationPresentation,
    >,
    theme: DesktopTheme,
    window_management: aurea_desktop_api::window_management::WindowManagementPreferences,
    active_workspace: usize,
    settings_section: aurea_desktop_api::desktop_interaction::SettingsSection,
    locale: Locale,
    emoji_query: &str,
    emoji_category: &str,
    emoji_recents: &[String],
    emoji_selected_index: usize,
    emoji_selected_variant_index: usize,
    input_availability: aurea_desktop_api::desktop_interaction::InputMethodAvailability,
    snap_layout_selected_index: usize,
// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Raster snapshot builders shared by the Smithay output artwork presenters.

use aurea_desktop_api::appearance::{ColorScheme, SemanticColorRole};
use aurea_human_interfaces::{MaterialRole, resolve_color, resolve_material};

use super::*;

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

/// Builds a low-alpha neutral-blue accent sweep with soft transparent edges.
pub(super) fn workspace_transition_snapshot() -> Result<ShmBufferSnapshot, String> {
    const WIDTH: usize = 256;
    const HEIGHT: usize = 256;
    let mut pixels = vec![0_u8; WIDTH * HEIGHT * 4];
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let normalized = (x as f32 / (WIDTH - 1) as f32 - 0.5).abs() * 2.0;
            let edge = (1.0 - normalized).clamp(0.0, 1.0);
            let alpha = (edge * edge * 30.0).round() as u8;
            let offset = (y * WIDTH + x) * 4;
            let red = (116_u16 * u16::from(alpha) / 255) as u8;
            let green = (164_u16 * u16::from(alpha) / 255) as u8;
            let blue = (210_u16 * u16::from(alpha) / 255) as u8;
            pixels[offset..offset + 4].copy_from_slice(&[red, green, blue, alpha]);
        }
    }
    ShmBufferSnapshot::from_rgba8(WIDTH as u32, HEIGHT as u32, pixels)
        .map_err(|error| format!("AureaOS workspace transition artwork is invalid: {error}"))
}

/// Rasterizes a white seven-segment workspace digit on a subtle dark plate.
pub(super) fn workspace_number_snapshot(workspace: u8) -> Result<ShmBufferSnapshot, String> {
    const WIDTH: usize = 256;
    const HEIGHT: usize = 256;
    let mut pixels = vec![0_u8; WIDTH * HEIGHT * 4];
    for y in 18..238 {
        for x in 18..238 {
            let edge = x < 22 || y < 22 || x >= 234 || y >= 234;
            let alpha = if edge { 184 } else { 160 };
            let offset = (y * WIDTH + x) * 4;
            pixels[offset..offset + 4].copy_from_slice(&[12, 18, 28, alpha]);
        }
    }

    let segments: [[bool; 7]; 5] = [
        [true, true, true, true, true, true, false],
        [false, true, true, false, false, false, false],
        [true, true, false, true, true, false, true],
        [true, true, true, true, false, false, true],
        [false, true, true, false, false, true, true],
    ];
    let active = segments.get(usize::from(workspace)).ok_or_else(|| {
        format!("Workspace OSD received unsupported workspace number {workspace}")
    })?;
    let bars = [
        (80, 46, 176, 62),
        (168, 58, 184, 124),
        (168, 132, 184, 198),
        (80, 194, 176, 210),
        (72, 132, 88, 198),
        (72, 58, 88, 124),
        (80, 120, 176, 136),
    ];
    for (enabled, (left, top, right, bottom)) in active.iter().zip(bars) {
        if !enabled {
            continue;
        }
        for y in top..bottom {
            for x in left..right {
                let offset = (y * WIDTH + x) * 4;
                pixels[offset..offset + 4].copy_from_slice(&[255, 255, 255, 255]);
            }
        }
    }
    ShmBufferSnapshot::from_rgba8(WIDTH as u32, HEIGHT as u32, pixels)
        .map_err(|error| format!("AureaOS workspace OSD is invalid: {error}"))
}

/// Renders a Fluent Snap Group badge with a rounded material plate,
/// overlapping-window glyph and a readable member count.
pub(super) fn snap_group_badge_snapshot(
    member_count: usize,
    theme: DesktopTheme,
) -> Result<ShmBufferSnapshot, String> {
    const WIDTH: usize = 64;
    const HEIGHT: usize = 30;
    const RADIUS: f32 = 9.0;
    let accent = semantic_rgb(theme, SemanticColorRole::PrimaryAccent);
    let foreground = semantic_rgb(theme, SemanticColorRole::TextOnAccent);
    let mut pixels = vec![0_u8; WIDTH * HEIGHT * 4];

    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let cx = px.clamp(RADIUS, WIDTH as f32 - RADIUS);
            let cy = py.clamp(RADIUS, HEIGHT as f32 - RADIUS);
            let distance = ((px - cx).powi(2) + (py - cy).powi(2)).sqrt();
            let coverage = (RADIUS + 0.5 - distance).clamp(0.0, 1.0);
            if coverage <= 0.0 {
                continue;
            }
            let edge = x <= 1 || y <= 1 || x + 2 >= WIDTH || y + 2 >= HEIGHT;
            let alpha = (coverage * if edge { 218.0 } else { 242.0 }).round() as u8;
            let offset = (y * WIDTH + x) * 4;
            pixels[offset..offset + 4].copy_from_slice(&[
                (u16::from(accent[0]) * u16::from(alpha) / 255) as u8,
                (u16::from(accent[1]) * u16::from(alpha) / 255) as u8,
                (u16::from(accent[2]) * u16::from(alpha) / 255) as u8,
                alpha,
            ]);
        }
    }

    // Two offset Fluent window outlines make the badge read as a group.
    for (left, top, right, bottom) in [(9_usize, 8_usize, 24_usize, 21_usize), (13, 5, 28, 18)] {
        for x in left..right {
            for y in [top, bottom - 1] {
                let offset = (y * WIDTH + x) * 4;
                pixels[offset..offset + 4].copy_from_slice(&[
                    (u16::from(foreground[0]) * 230 / 255) as u8,
                    (u16::from(foreground[1]) * 230 / 255) as u8,
                    (u16::from(foreground[2]) * 230 / 255) as u8,
                    230,
                ]);
            }
        }
        for y in top..bottom {
            for x in [left, right - 1] {
                let offset = (y * WIDTH + x) * 4;
                pixels[offset..offset + 4].copy_from_slice(&[
                    (u16::from(foreground[0]) * 230 / 255) as u8,
                    (u16::from(foreground[1]) * 230 / 255) as u8,
                    (u16::from(foreground[2]) * 230 / 255) as u8,
                    230,
                ]);
            }
        }
    }

    let count = member_count.min(99).to_string();
    draw_ui_text(&mut pixels, WIDTH, HEIGHT, &count, 48, 19, 12.0, foreground)?;
    ShmBufferSnapshot::from_rgba8(WIDTH as u32, HEIGHT as u32, pixels)
        .map_err(|error| format!("AureaOS Snap group badge is invalid: {error}"))
}

pub(super) fn snap_assist_preview_revision(candidate_id: &str, revision: u64) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    candidate_id.hash(&mut hasher);
    revision.hash(&mut hasher);
    hasher.finish()
}

pub(super) fn title_revision(title: &str, index: usize) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    title.hash(&mut hasher);
    index.hash(&mut hasher);
    hasher.finish()
}

/// Rasterizes a compact, transparent Snap Bar caption using semantic theme colors.
pub(super) fn snap_bar_label_snapshot(
    label: &str,
    selected: bool,
    theme: DesktopTheme,
) -> Result<ShmBufferSnapshot, String> {
    const WIDTH: usize = 320;
    const HEIGHT: usize = 36;
    let mut pixels = vec![0_u8; WIDTH * HEIGHT * 4];
    let foreground = if selected {
        semantic_rgb(theme, SemanticColorRole::TextOnAccent)
    } else {
        semantic_rgb(theme, SemanticColorRole::PrimaryText)
    };
    draw_ui_text(&mut pixels, WIDTH, HEIGHT, label, 12, 23, 12.0, foreground)?;
    ShmBufferSnapshot::from_rgba8(WIDTH as u32, HEIGHT as u32, pixels)
        .map_err(|error| format!("AureaOS Snap Bar label artwork is invalid: {error}"))
}

/// Renders the localized instruction surface shown while Snap Assist is active.
pub(super) fn snap_assist_guidance_snapshot(
    theme: DesktopTheme,
    locale: aurea_human_interfaces::localization::Locale,
) -> Result<ShmBufferSnapshot, String> {
    const WIDTH: usize = 520;
    const HEIGHT: usize = 72;
    const RADIUS: usize = 12;
    let surface = semantic_rgb(theme, SemanticColorRole::ElevatedSurface);
    let border = semantic_rgb(theme, SemanticColorRole::SubtleBorder);
    let accent = semantic_rgb(theme, SemanticColorRole::PrimaryAccent);
    let primary = semantic_rgb(theme, SemanticColorRole::PrimaryText);
    let secondary = semantic_rgb(theme, SemanticColorRole::SecondaryText);
    let mut pixels = vec![0_u8; WIDTH * HEIGHT * 4];

    // Rounded shadow and glass-like surface, matching the floating Snap Layout picker.
    for y in 2..HEIGHT {
        for x in 2..WIDTH - 2 {
            let nx = x.clamp(RADIUS + 2, WIDTH - RADIUS - 3);
            let ny = y.clamp(RADIUS + 2, HEIGHT - RADIUS - 3);
            let dx = x as i32 - nx as i32;
            let dy = y as i32 - ny as i32;
            if dx * dx + dy * dy > (RADIUS * RADIUS) as i32 {
                continue;
            }
            let edge = x <= RADIUS + 2
                || x >= WIDTH - RADIUS - 3
                || y <= RADIUS + 2
                || y >= HEIGHT - RADIUS - 3;
            let offset = (y * WIDTH + x) * 4;
            if y < 5 {
                pixels[offset..offset + 4].copy_from_slice(&[0, 0, 0, 30]);
            } else {
                let color = if edge { border } else { surface };
                let alpha = if edge { 220 } else { 238 };
                pixels[offset..offset + 4].copy_from_slice(&[color[0], color[1], color[2], alpha]);
            }
        }
    }

    // A slim accent rail gives the instruction a clear anchor without turning
    // the overlay into another opaque application window.
    for y in 20..52 {
        let offset = (y * WIDTH + 18) * 4;
        pixels[offset..offset + 4].copy_from_slice(&[accent[0], accent[1], accent[2], 255]);
    }
    draw_ui_text(
        &mut pixels,
        WIDTH,
        HEIGHT,
        SettingsText::SnapAssistTitle.resolve(locale),
        32,
        31,
        13.0,
        primary,
    )?;
    draw_ui_text(
        &mut pixels,
        WIDTH,
        HEIGHT,
        SettingsText::SnapAssistHint.resolve(locale),
        32,
        51,
        8.0,
        secondary,
    )?;

    ShmBufferSnapshot::from_rgba8(WIDTH as u32, HEIGHT as u32, pixels)
        .map_err(|error| format!("AureaOS Snap Assist guidance artwork is invalid: {error}"))
}

/// Rasterizes a compact Fluent-style title plate for one Snap Assist candidate.
pub(super) fn snap_assist_title_snapshot(
    title: &str,
    selected: bool,
    theme: DesktopTheme,
) -> Result<ShmBufferSnapshot, String> {
    const WIDTH: usize = 320;
    const HEIGHT: usize = 36;
    let mut pixels = vec![0_u8; WIDTH * HEIGHT * 4];
    // Resolve both states from the shared appearance contract so Snap Assist
    // remains legible and coherent in light and dark desktop themes.
    let background = if selected {
        semantic_rgb(theme, SemanticColorRole::PrimaryAccent)
    } else {
        semantic_rgb(theme, SemanticColorRole::ElevatedSurface)
    };
    let foreground = if selected {
        semantic_rgb(theme, SemanticColorRole::TextOnAccent)
    } else {
        semantic_rgb(theme, SemanticColorRole::PrimaryText)
    };
    let marker_color = if selected {
        semantic_rgb(theme, SemanticColorRole::TextOnAccent)
    } else {
        semantic_rgb(theme, SemanticColorRole::PrimaryAccent)
    };
    let marker_cutout = semantic_rgb(theme, SemanticColorRole::PrimaryAccent);
    let (fill_alpha, edge_alpha) = if selected { (244, 255) } else { (224, 240) };
    // Rounded title plates echo the floating Snap Layout cards. Transparent
    // corners preserve the live desktop instead of producing hard rectangles.
    const RADIUS: usize = 7;
    let radius_squared = (RADIUS * RADIUS) as i64;
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let nearest_x = if x < RADIUS {
                RADIUS
            } else if x >= WIDTH - RADIUS {
                WIDTH - RADIUS - 1
            } else {
                x
            };
            let nearest_y = if y < RADIUS {
                RADIUS
            } else if y >= HEIGHT - RADIUS {
                HEIGHT - RADIUS - 1
            } else {
                y
            };
            let dx = x as i64 - nearest_x as i64;
            let dy = y as i64 - nearest_y as i64;
            if dx * dx + dy * dy > radius_squared {
                continue;
            }
            let alpha = if y < 1 || y + 1 == HEIGHT {
                edge_alpha
            } else {
                fill_alpha
            };
            let offset = (y * WIDTH + x) * 4;
            // A restrained vertical tint gives the title plate a little
            // material depth while keeping selected and idle states calm.
            let highlight = if selected { 12_i16 } else { 7_i16 };
            let shade = highlight * (HEIGHT.saturating_sub(y) as i16) / HEIGHT as i16;
            let color = background.map(|channel| (i16::from(channel) + shade).clamp(0, 255) as u8);
            pixels[offset..offset + 4].copy_from_slice(&[color[0], color[1], color[2], alpha]);
        }
    }
    if selected {
        // A fine upper highlight and a restrained leading accent give the
        // focused title plate a layered Fluent finish without adding bulk.
        for x in RADIUS..(WIDTH - RADIUS) {
            let alpha = if !(RADIUS + 28..=WIDTH - RADIUS - 28).contains(&x) {
                112
            } else {
                176
            };
            for y in 1..3 {
                let offset = (y * WIDTH + x) * 4;
                pixels[offset..offset + 4].copy_from_slice(&[
                    foreground[0],
                    foreground[1],
                    foreground[2],
                    alpha,
                ]);
            }
        }
        for y in (RADIUS + 2)..(HEIGHT - RADIUS - 2) {
            let offset = (y * WIDTH + 2) * 4;
            pixels[offset..offset + 4].copy_from_slice(&[
                foreground[0],
                foreground[1],
                foreground[2],
                232,
            ]);
        }
    }
    // A compact Fluent selection marker makes keyboard/pointer focus
    // recognizable without relying on the background color alone.
    let text_left = if selected {
        let center = (10_i32, 18_i32);
        for y in 13..23 {
            for x in 5..15 {
                let dx = x - center.0;
                let dy = y - center.1;
                if dx * dx + dy * dy <= 25 {
                    let offset = (y as usize * WIDTH + x as usize) * 4;
                    pixels[offset..offset + 4].copy_from_slice(&[
                        marker_color[0],
                        marker_color[1],
                        marker_color[2],
                        255,
                    ]);
                }
            }
        }
        // Cut a small Fluent check into the selection dot so the active
        // candidate is identifiable by shape as well as color.
        for (x, y) in [
            (7_usize, 18_usize),
            (8, 19),
            (9, 20),
            (10, 19),
            (11, 18),
            (12, 17),
        ] {
            let offset = (y * WIDTH + x) * 4;
            pixels[offset..offset + 4].copy_from_slice(&[
                marker_cutout[0],
                marker_cutout[1],
                marker_cutout[2],
                255,
            ]);
        }
        22
    } else {
        12
    };
    let label = if title.chars().count() > 38 {
        let shortened = title.chars().take(35).collect::<String>();
        format!("{shortened}…")
    } else {
        title.to_owned()
    };
    draw_ui_text(
        &mut pixels,
        WIDTH,
        HEIGHT,
        &label,
        text_left,
        23,
        12.0,
        foreground,
    )?;
    ShmBufferSnapshot::from_rgba8(WIDTH as u32, HEIGHT as u32, pixels)
        .map_err(|error| format!("AureaOS Snap Assist title artwork is invalid: {error}"))
}

/// Rasterizes a theme-aware rounded backing plate for a Snap Assist thumbnail.
/// Draws only the animated focus outline; card contents remain untouched beneath it.
pub(super) fn snap_assist_focus_ring_snapshot(
    width: u32,
    height: u32,
    theme: DesktopTheme,
) -> Result<ShmBufferSnapshot, String> {
    let width =
        usize::try_from(width).map_err(|_| "Snap Assist focus width is not representable")?;
    let height =
        usize::try_from(height).map_err(|_| "Snap Assist focus height is not representable")?;
    if width < 16 || height < 16 || width > 512 || height > 256 {
        return Err("Snap Assist focus dimensions are outside the supported range".to_owned());
    }
    let accent = semantic_rgb(theme, SemanticColorRole::PrimaryAccent);
    let mut pixels = vec![0_u8; width * height * 4];
    let radius = 10_usize;
    for y in 1..height.saturating_sub(1) {
        for x in 1..width.saturating_sub(1) {
            let edge = x.min(width - 1 - x).min(y).min(height - 1 - y);
            let alpha = match edge {
                1 => 92_u8,
                2 => 58_u8,
                3 => 28_u8,
                _ => continue,
            };
            let nearest_x = x.clamp(radius, width - radius - 1);
            let nearest_y = y.clamp(radius, height - radius - 1);
            let dx = x as i64 - nearest_x as i64;
            let dy = y as i64 - nearest_y as i64;
            if dx * dx + dy * dy > (radius * radius) as i64 {
                continue;
            }
            let offset = (y * width + x) * 4;
            pixels[offset..offset + 4].copy_from_slice(&[
                (u16::from(accent[0]) * u16::from(alpha) / 255) as u8,
                (u16::from(accent[1]) * u16::from(alpha) / 255) as u8,
                (u16::from(accent[2]) * u16::from(alpha) / 255) as u8,
                alpha,
            ]);
        }
    }
    ShmBufferSnapshot::from_rgba8(width as u32, height as u32, pixels)
        .map_err(|error| format!("AureaOS Snap Assist focus ring is invalid: {error}"))
}

pub(super) fn snap_assist_thumbnail_frame_snapshot(
    width: u32,
    height: u32,
    theme: DesktopTheme,
    selected: bool,
) -> Result<ShmBufferSnapshot, String> {
    let width =
        usize::try_from(width).map_err(|_| "Snap Assist frame width is not representable")?;
    let height =
        usize::try_from(height).map_err(|_| "Snap Assist frame height is not representable")?;
    if width < 16 || height < 16 || width > 512 || height > 256 {
        return Err("Snap Assist frame dimensions are outside the supported range".to_owned());
    }
    let surface = semantic_rgb(theme, SemanticColorRole::ElevatedSurface);
    let border = semantic_rgb(
        theme,
        if selected {
            SemanticColorRole::PrimaryAccent
        } else {
            SemanticColorRole::SubtleBorder
        },
    );
    let highlight = semantic_rgb(
        theme,
        if selected {
            SemanticColorRole::TextOnAccent
        } else {
            SemanticColorRole::PrimaryText
        },
    );
    let mut pixels = vec![0_u8; width * height * 4];

    // A soft, offset silhouette gives each preview separation from bright
    // wallpaper without introducing a heavy opaque card.
    let shadow_left = 2_usize;
    let shadow_top = 3_usize;
    let shadow_right = width.saturating_sub(2);
    let shadow_bottom = height.saturating_sub(1);
    let shadow_radius = 10_usize;
    for y in shadow_top..shadow_bottom {
        for x in shadow_left..shadow_right {
            let nearest_x = if x < shadow_left + shadow_radius {
                shadow_left + shadow_radius
            } else if x >= shadow_right.saturating_sub(shadow_radius) {
                shadow_right.saturating_sub(shadow_radius + 1)
            } else {
                x
            };
            let nearest_y = if y < shadow_top + shadow_radius {
                shadow_top + shadow_radius
            } else if y >= shadow_bottom.saturating_sub(shadow_radius) {
                shadow_bottom.saturating_sub(shadow_radius + 1)
            } else {
                y
            };
            let dx = x as i64 - nearest_x as i64;
            let dy = y as i64 - nearest_y as i64;
            if dx * dx + dy * dy > (shadow_radius * shadow_radius) as i64 {
                continue;
            }
            let distance_to_edge = (x - shadow_left)
                .min(shadow_right - 1 - x)
                .min(y - shadow_top)
                .min(shadow_bottom - 1 - y);
            let alpha = if distance_to_edge <= 1 {
                54_u8
            } else if distance_to_edge <= 3 {
                34_u8
            } else {
                18_u8
            };
            let offset = (y * width + x) * 4;
            pixels[offset..offset + 4].copy_from_slice(&[0, 0, 0, alpha]);
        }
    }

    // The active card receives a soft accent halo outside its plate and
    // a crisp inner keyline. This keeps focus legible over both bright and
    // dark desktop content without turning the entire thumbnail into a slab.
    if selected {
        let accent = semantic_rgb(theme, SemanticColorRole::PrimaryAccent);
        for y in 1..height.saturating_sub(1) {
            for x in 1..width.saturating_sub(1) {
                let edge_distance = x.min(width - 1 - x).min(y).min(height - 1 - y);
                let alpha = match edge_distance {
                    1 => 54_u8,
                    2 => 34_u8,
                    _ => continue,
                };
                let offset = (y * width + x) * 4;
                pixels[offset..offset + 4].copy_from_slice(&[
                    (u16::from(accent[0]) * u16::from(alpha) / 255) as u8,
                    (u16::from(accent[1]) * u16::from(alpha) / 255) as u8,
                    (u16::from(accent[2]) * u16::from(alpha) / 255) as u8,
                    alpha,
                ]);
            }
        }
    }

    // The visible plate is inset from the shadow and keeps the shared theme
    // surface, subtle border and restrained Fluent top reflection.
    let inset = 4_usize;
    let plate_width = width - inset * 2;
    let plate_height = height - inset * 2;
    let radius = 8_usize.min(plate_width / 2).min(plate_height / 2);
    let radius_squared = (radius * radius) as i64;
    for local_y in 0..plate_height {
        for local_x in 0..plate_width {
            let nearest_x = if local_x < radius {
                radius
            } else if local_x >= plate_width - radius {
                plate_width - radius - 1
            } else {
                local_x
            };
            let nearest_y = if local_y < radius {
                radius
            } else if local_y >= plate_height - radius {
                plate_height - radius - 1
            } else {
                local_y
            };
            let dx = local_x as i64 - nearest_x as i64;
            let dy = local_y as i64 - nearest_y as i64;
            if dx * dx + dy * dy > radius_squared {
                continue;
            }
            let x = local_x + inset;
            let y = local_y + inset;
            let edge = local_x < 2
                || local_y < 2
                || local_x + 2 >= plate_width
                || local_y + 2 >= plate_height;
            let top_glint = local_y == 2 && local_x >= radius && local_x + radius < plate_width;
            let color = if top_glint {
                highlight
            } else if edge {
                border
            } else {
                surface
            };
            let alpha = if top_glint {
                144_u8
            } else if edge && selected {
                248_u8
            } else if edge {
                216_u8
            } else {
                232_u8
            };
            let offset = (y * width + x) * 4;
            pixels[offset..offset + 4].copy_from_slice(&[
                (u16::from(color[0]) * u16::from(alpha) / 255) as u8,
                (u16::from(color[1]) * u16::from(alpha) / 255) as u8,
                (u16::from(color[2]) * u16::from(alpha) / 255) as u8,
                alpha,
            ]);
        }
    }
    if selected {
        // A second fine keyline sits just inside the selected plate. It gives
        // the focused card a stable silhouette even when its preview is busy.
        let accent = semantic_rgb(theme, SemanticColorRole::PrimaryAccent);
        let line = 6_usize;
        if width > line * 2 && height > line * 2 {
            for y in line..height - line {
                for x in line..width - line {
                    if x != line && x != width - line - 1 && y != line && y != height - line - 1 {
                        continue;
                    }
                    let offset = (y * width + x) * 4;
                    pixels[offset..offset + 4]
                        .copy_from_slice(&[accent[0], accent[1], accent[2], 220]);
                }
            }
        }
    }
    ShmBufferSnapshot::from_rgba8(width as u32, height as u32, pixels)
        .map_err(|error| format!("AureaOS Snap Assist thumbnail frame is invalid: {error}"))
}

/// Builds a full-output translucent black layer using premultiplied RGBA.
pub(super) fn panel_dimmer_snapshot() -> Result<ShmBufferSnapshot, String> {
    const SIZE: usize = 256;
    const ALPHA: u8 = 112;
    let mut pixels = vec![0_u8; SIZE * SIZE * 4];
    let (pixel_chunks, remainder) = pixels.as_chunks_mut::<4>();
    debug_assert!(remainder.is_empty());
    for pixel in pixel_chunks {
        *pixel = [0, 0, 0, ALPHA];
    }
    ShmBufferSnapshot::from_rgba8(SIZE as u32, SIZE as u32, pixels)
        .map_err(|error| format!("AureaOS panel dimmer is invalid: {error}"))
}

pub(super) fn context_menu_labels_key(
    menu: &aurea_desktop_api::desktop::DesktopContextMenuLayout,
    theme: DesktopTheme,
    locale: Locale,
) -> DesktopIconTextureKey {
    use std::hash::{Hash, Hasher};

    let bounds = menu.placement().bounds();
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    locale.language_tag().hash(&mut hasher);
    match theme {
        DesktopTheme::Light => 1_u8,
        DesktopTheme::Dark => 2_u8,
    }
    .hash(&mut hasher);
    bounds.width().hash(&mut hasher);
    bounds.height().hash(&mut hasher);
    for item in menu.items() {
        item.command().hash(&mut hasher);
        item.is_enabled().hash(&mut hasher);
        item.region().hash(&mut hasher);
        let row = item.bounds();
        row.origin().x.hash(&mut hasher);
        row.origin().y.hash(&mut hasher);
        row.width().hash(&mut hasher);
        row.height().hash(&mut hasher);
    }
    DesktopIconTextureKey {
        asset_id: "system:context-menu-localized-labels",
        revision: hasher.finish(),
        pixel_size: bounds.width(),
    }
}

pub(super) fn context_menu_labels_snapshot(
    menu: &aurea_desktop_api::desktop::DesktopContextMenuLayout,
    theme: DesktopTheme,
    locale: Locale,
) -> Result<ShmBufferSnapshot, String> {
    use aurea_desktop_api::desktop::DesktopContextMenuRegion;

    let bounds = menu.placement().bounds();
    let width =
        usize::try_from(bounds.width()).map_err(|_| "Context menu width is not representable")?;
    let height =
        usize::try_from(bounds.height()).map_err(|_| "Context menu height is not representable")?;
    if width == 0 || height == 0 || width > 2048 || height > 4096 {
        return Err(
            "Context menu label surface dimensions are outside the supported range".to_owned(),
        );
    }

    let foreground = semantic_rgb(theme, SemanticColorRole::PrimaryText);
    let mut pixels = vec![0_u8; width * height * 4];
    let origin = bounds.origin();
    for item in menu.items() {
        // The primary command strip is intentionally icon-led, like a compact
        // command bar. Secondary rows always pair the semantic glyph with text.
        if matches!(item.region(), DesktopContextMenuRegion::Primary) {
            continue;
        }
        let presentation = aurea_human_interfaces::MenuCommandPresentation::new(item.command());
        let label = presentation.label(locale);
        let row = item.bounds();
        let row_origin = row.origin();
        let x = 48;
        let baseline = usize::try_from(row_origin.y.saturating_sub(origin.y))
            .unwrap_or(0)
            .saturating_add(24)
            .min(height.saturating_sub(1)) as i32;
        draw_ui_text(
            &mut pixels,
            width,
            height,
            label,
            x,
            baseline,
            14.0,
            if item.is_enabled() {
                foreground
            } else {
                semantic_rgb(theme, SemanticColorRole::SecondaryText)
            },
        )?;
    }
    ShmBufferSnapshot::from_rgba8(width as u32, height as u32, pixels)
        .map_err(|error| format!("AureaOS localized context-menu labels are invalid: {error}"))
}

pub(super) fn launcher_power_label_key(
    action: PowerAction,
    theme: DesktopTheme,
    locale: Locale,
) -> DesktopIconTextureKey {
    let action_name = match action {
        PowerAction::Shutdown => "shutdown",
        PowerAction::Restart => "restart",
        PowerAction::Suspend => "suspend",
    };
    let theme_name = match theme {
        DesktopTheme::Light => "light",
        DesktopTheme::Dark => "dark",
    };
    let revision = locale.language_tag().bytes().fold(0_u64, |hash, byte| {
        hash.wrapping_mul(31).wrapping_add(u64::from(byte))
    });
    let asset_id = match (action_name, theme_name) {
        ("shutdown", "light") => "system:launcher-power-label:shutdown:light",
        ("shutdown", "dark") => "system:launcher-power-label:shutdown:dark",
        ("restart", "light") => "system:launcher-power-label:restart:light",
        ("restart", "dark") => "system:launcher-power-label:restart:dark",
        ("suspend", "light") => "system:launcher-power-label:suspend:light",
        ("suspend", "dark") => "system:launcher-power-label:suspend:dark",
        _ => unreachable!("power action and theme mapping is exhaustive"),
    };
    DesktopIconTextureKey {
        asset_id,
        revision,
        pixel_size: 96,
    }
}

pub(super) fn launcher_power_label_snapshot(
    action: PowerAction,
    theme: DesktopTheme,
    locale: Locale,
) -> Result<ShmBufferSnapshot, String> {
    const SIZE: usize = 96;
    let label = match action {
        PowerAction::Shutdown => SettingsText::PowerShutdown.resolve(locale),
        PowerAction::Restart => SettingsText::PowerRestart.resolve(locale),
        PowerAction::Suspend => SettingsText::PowerSuspend.resolve(locale),
    };
    let foreground = semantic_rgb(theme, SemanticColorRole::PrimaryText);
    let mut pixels = vec![0_u8; SIZE * SIZE * 4];
    let estimated_width = (label.chars().count() as i32 * 7).min(SIZE as i32);
    let origin_x = ((SIZE as i32 - estimated_width) / 2).max(0);
    draw_ui_text(
        &mut pixels,
        SIZE,
        SIZE,
        label,
        origin_x,
        82,
        11.0,
        foreground,
    )?;
    ShmBufferSnapshot::from_rgba8(SIZE as u32, SIZE as u32, pixels)
        .map_err(|error| format!("AureaOS Launcher power label is invalid: {error}"))
}

/// Builds a neutral panel plate. Real application thumbnails are supplied
/// separately from committed Wayland SHM snapshots.
#[expect(
    clippy::too_many_arguments,
    reason = "The snapshot compositor receives independent, immutable presentation inputs; keeping them explicit avoids coupling the artwork renderer to mutable compositor state."
)]
fn settings_section_presentation(
    section: aurea_desktop_api::desktop_interaction::SettingsSection,
    locale: Locale,
) -> (usize, &'static str) {
    use aurea_desktop_api::desktop_interaction::SettingsSection as Section;
    let (index, label) = match section {
        Section::General => (0, SettingsText::General),
        Section::Appearance => (1, SettingsText::Appearance),
        Section::DisplayVideo => (2, SettingsText::DisplayVideo),
        Section::Network => (3, SettingsText::Network),
        Section::BluetoothDevices => (4, SettingsText::BluetoothDevices),
        Section::Sound => (5, SettingsText::Sound),
        Section::Power => (6, SettingsText::Power),
        Section::KeyboardMouseTouchpad => (7, SettingsText::KeyboardMouseTouchpad),
        Section::WindowManagement => (8, SettingsText::WindowManagement),
        Section::PrivacySecurity => (9, SettingsText::PrivacySecurity),
        Section::Accessibility => (10, SettingsText::Accessibility),
        Section::About => (11, SettingsText::About),
    };
    (index, label.resolve(locale))
}

/// Full-resolution native Settings canvas. Kept separate from the compact
/// overview artwork so the Settings surface can grow without changing the
/// pixel geometry of unrelated desktop panels.
fn system_settings_snapshot(
    theme: DesktopTheme,
    section: aurea_desktop_api::desktop_interaction::SettingsSection,
    locale: Locale,
) -> Result<ShmBufferSnapshot, String> {
    const WIDTH: usize = 960;
    const HEIGHT: usize = 600;
    const SIDEBAR: usize = 276;
    let background = material_rgba(theme, MaterialRole::WindowMica);
    let primary = semantic_rgb(theme, SemanticColorRole::PrimaryText);
    let secondary = semantic_rgb(theme, SemanticColorRole::SecondaryText);
    let border = semantic_rgba(theme, SemanticColorRole::SubtleBorder);
    let panel = semantic_rgba(theme, SemanticColorRole::PanelSurface);
    let elevated = semantic_rgba(theme, SemanticColorRole::ElevatedSurface);
    let accent = semantic_rgba(theme, SemanticColorRole::PrimaryAccent);
    let mut pixels = vec![0_u8; WIDTH * HEIGHT * 4];

    let (chunks, remainder) = pixels.as_chunks_mut::<4>();
    debug_assert!(remainder.is_empty());
    for pixel in chunks { *pixel = background; }

    // Persistent macOS-inspired navigation rail, rendered with AureaOS
    // Fluent spacing, Mica material and semantic accent tokens.
    fill_rounded_panel_rect(&mut pixels, 12, 12, WIDTH - 12, HEIGHT - 12, 20, border);
    fill_rounded_panel_rect(&mut pixels, 14, 14, WIDTH - 14, HEIGHT - 14, 18, background);
    fill_rounded_panel_rect(&mut pixels, 18, 18, SIDEBAR, HEIGHT - 18, 14, panel);
    fill_panel_rect(&mut pixels, SIDEBAR, 18, SIDEBAR + 2, HEIGHT - 18, border);

    draw_ui_text(&mut pixels, WIDTH, HEIGHT, "AureaOS", 42, 58, 18.0, primary)?;
    draw_ui_text(&mut pixels, WIDTH, HEIGHT, SettingsText::General.resolve(locale), 42, 104, 11.0, secondary)?;

    let categories = [
        SettingsText::General, SettingsText::Appearance, SettingsText::DisplayVideo,
        SettingsText::Network, SettingsText::BluetoothDevices, SettingsText::Sound,
        SettingsText::Power, SettingsText::KeyboardMouseTouchpad,
        SettingsText::WindowManagement, SettingsText::PrivacySecurity,
        SettingsText::Accessibility, SettingsText::About,
    ];
    let (selected, title) = settings_section_presentation(section, locale);
    let row_top = 132usize;
    let row_height = 32usize;
    for (index, label) in categories.iter().enumerate() {
        let top = row_top + index * row_height;
        if index == selected {
            fill_rounded_panel_rect(
                &mut pixels, 30, top - 20, SIDEBAR - 20, top + 8, 8,
                [accent[0], accent[1], accent[2], 72],
            );
            fill_rounded_panel_rect(
                &mut pixels, 30, top - 16, 33, top + 4, 2, accent,
            );
        }
        draw_ui_text(
            &mut pixels, WIDTH, HEIGHT, label.resolve(locale),
            48, top, 10.0, if index == selected { primary } else { secondary },
        )?;
    }

    // Main page header and search affordance.
    draw_ui_text(&mut pixels, WIDTH, HEIGHT, title, 324, 76, 25.0, primary)?;
    fill_rounded_panel_rect(&mut pixels, 324, 104, 916, 146, 10, border);
    fill_rounded_panel_rect(&mut pixels, 326, 106, 914, 144, 9, elevated);
    draw_ui_text(&mut pixels, WIDTH, HEIGHT, "⌕", 346, 132, 16.0, secondary)?;
    fill_rounded_panel_rect(&mut pixels, 378, 126, 660, 128, 1, border);

    // Page content is deliberately neutral until each service module
    // contributes its own typed state and real controls.
    fill_rounded_panel_rect(&mut pixels, 324, 170, 916, 310, 12, border);
    fill_rounded_panel_rect(&mut pixels, 326, 172, 914, 308, 11, elevated);
    fill_rounded_panel_rect(&mut pixels, 354, 204, 430, 210, 2, accent);
    fill_rounded_panel_rect(&mut pixels, 354, 232, 850, 236, 2, border);
    fill_rounded_panel_rect(&mut pixels, 354, 254, 790, 258, 2, border);
    fill_rounded_panel_rect(&mut pixels, 354, 276, 720, 280, 2, border);

    for (left, top, right, bottom) in [
        (324, 338, 510, 470), (526, 338, 712, 470), (728, 338, 916, 470),
    ] {
        fill_rounded_panel_rect(&mut pixels, left, top + 4, right, bottom + 4, 10, border);
        fill_rounded_panel_rect(&mut pixels, left + 2, top, right - 2, bottom, 9, elevated);
        fill_rounded_panel_rect(&mut pixels, left + 22, top + 28, right - 24, top + 32, 2, border);
        fill_rounded_panel_rect(&mut pixels, left + 22, top + 52, right - 42, top + 56, 2, border);
        fill_rounded_panel_rect(&mut pixels, left + 22, top + 76, right - 60, top + 80, 2, border);
    }
    draw_ui_text(&mut pixels, WIDTH, HEIGHT, "AureaOS", 324, 536, 10.0, secondary)?;

    ShmBufferSnapshot::from_rgba8(WIDTH as u32, HEIGHT as u32, pixels)
        .map_err(|error| format!("AureaOS System Settings artwork is invalid: {error}"))
}

pub(super) fn overview_panel_snapshot(
    panel: DesktopPanelKind,
    power_confirmation: Option<
        aurea_desktop_api::desktop_interaction::PowerConfirmationPresentation,
    >,
    theme: DesktopTheme,
    window_management: aurea_desktop_api::window_management::WindowManagementPreferences,
    active_workspace: usize,
    settings_section: aurea_desktop_api::desktop_interaction::SettingsSection,
    locale: Locale,
    emoji_query: &str,
    emoji_category: &str,
    emoji_recents: &[String],
    emoji_selected_index: usize,
    emoji_selected_variant_index: usize,
    input_availability: aurea_desktop_api::desktop_interaction::InputMethodAvailability,
    snap_layout_selected_index: usize,
 ) -> Result<ShmBufferSnapshot, String> {
    if panel == DesktopPanelKind::SystemSettings {
        return system_settings_snapshot(theme, settings_section, locale);
    }
    const WIDTH: usize = 256;
    const HEIGHT: usize = 160;
    let material = match panel {
        DesktopPanelKind::SnapLayouts => MaterialRole::SnapBar,
        DesktopPanelKind::SystemSettings | DesktopPanelKind::PowerConfirmation => {
            MaterialRole::WindowMica
        }
        DesktopPanelKind::Overview
        | DesktopPanelKind::AppExpose
        | DesktopPanelKind::EmojiPicker
        | DesktopPanelKind::ContextMenu => MaterialRole::FloatingAcrylic,
    };
    let background = material_rgba(theme, material);
    let primary_text = semantic_rgb(theme, SemanticColorRole::PrimaryText);
    let secondary_text = semantic_rgb(theme, SemanticColorRole::SecondaryText);
    let subtle_border = semantic_rgba(theme, SemanticColorRole::SubtleBorder);
    let panel_surface = semantic_rgba(theme, SemanticColorRole::PanelSurface);
    let elevated_surface = semantic_rgba(theme, SemanticColorRole::ElevatedSurface);
    let accent = semantic_rgba(theme, SemanticColorRole::PrimaryButtonFill);
    let accent_text = semantic_rgb(theme, SemanticColorRole::TextOnAccent);
    let mut pixels = vec![0_u8; WIDTH * HEIGHT * 4];
    if panel == DesktopPanelKind::SnapLayouts {
        // Keep the pixels outside the floating card transparent so the
        // desktop remains visible around its rounded Mica surface.
        fill_rounded_panel_rect(&mut pixels, 8, 8, 248, 152, 18, subtle_border);
        fill_rounded_panel_rect(&mut pixels, 11, 11, 245, 149, 15, background);
    } else {
        let (pixel_chunks, remainder) = pixels.as_chunks_mut::<4>();
        debug_assert!(remainder.is_empty());
        for pixel in pixel_chunks {
            *pixel = background;
        }
        fill_panel_rect(&mut pixels, 12, 12, 244, 148, subtle_border);
        fill_panel_rect(&mut pixels, 18, 18, 238, 142, background);
    }
    if panel == DesktopPanelKind::PowerConfirmation {
        // Distinct visual regions align with the compositor-owned hit targets.
        fill_panel_rect(&mut pixels, 38, 42, 218, 44, accent);
        fill_panel_rect(&mut pixels, 48, 62, 208, 66, subtle_border);
        fill_panel_rect(&mut pixels, 48, 74, 190, 76, elevated_surface);
        fill_panel_rect(&mut pixels, 48, 90, 208, 112, panel_surface);
        fill_panel_rect(&mut pixels, 48, 118, 144, 136, accent);
        fill_panel_rect(&mut pixels, 152, 118, 208, 136, elevated_surface);
    }
    if panel == DesktopPanelKind::SystemSettings {
        // Native Settings scaffold: persistent navigation rail and one
        // focused page. The active category comes from the shared semantic
        // Settings destination, not a renderer-local selection.
        fill_panel_rect(&mut pixels, 19, 19, 82, 141, panel_surface);
        fill_panel_rect(&mut pixels, 82, 19, 84, 141, subtle_border);
        let (selected_row, title) = settings_section_presentation(settings_section, locale);
        let selected_top = 25 + selected_row * 9;
        fill_rounded_panel_rect(
            &mut pixels,
            22,
            selected_top,
            79,
            selected_top + 8,
            3,
            [accent[0], accent[1], accent[2], 72],
        );
        draw_ui_text(
            &mut pixels,
            WIDTH,
            HEIGHT,
            title,
            94,
            34,
            9.0,
            primary_text,
        )?;
        fill_panel_rect(&mut pixels, 94, 40, 224, 42, subtle_border);
        for top in [56, 76, 96, 116] {
            fill_rounded_panel_rect(&mut pixels, 94, top, 224, top + 2, 1, subtle_border);
        }
        fill_panel_rect(&mut pixels, 174, 52, 226, 108, elevated_surface);
    }
    match panel {
        DesktopPanelKind::Overview => {
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                SettingsText::Overview.resolve(locale),
                24,
                38,
                13.0,
                primary_text,
            )?;
        }
        DesktopPanelKind::SnapLayouts => {
            let tile = semantic_rgba(theme, SemanticColorRole::SoftAccent);
            let text = primary_text;
            let frame = subtle_border;
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                SettingsText::ChooseLayout.resolve(locale),
                24,
                38,
                13.0,
                text,
            )?;
            // A quiet header rule anchors the picker title and separates it
            // from the interactive layout cards below.
            fill_rounded_panel_rect(
                &mut pixels,
                24,
                42,
                232,
                44,
                2,
                [subtle_border[0], subtle_border[1], subtle_border[2], 112],
            );
            fill_rounded_panel_rect(&mut pixels, 24, 42, 52, 44, 2, accent);

            // Six compact Windows-style arrangements in a balanced 3×2 grid.
            // Every miniature shares the same card bounds used by pointer hit testing.
            let cards = crate::tiling::snap_layout::SNAP_LAYOUT_CARDS.map(|card| card.bounds);
            let layouts: [[(i32, i32, i32, i32); 4]; 6] = [
                [
                    (29, 54, 57, 78),
                    (61, 54, 89, 78),
                    (0, 0, 0, 0),
                    (0, 0, 0, 0),
                ],
                [
                    (109, 54, 149, 78),
                    (153, 54, 171, 78),
                    (0, 0, 0, 0),
                    (0, 0, 0, 0),
                ],
                [
                    (189, 54, 207, 78),
                    (211, 54, 229, 78),
                    (233, 54, 251, 78),
                    (0, 0, 0, 0),
                ],
                [
                    (29, 104, 69, 128),
                    (73, 104, 89, 115),
                    (73, 117, 89, 128),
                    (0, 0, 0, 0),
                ],
                [
                    (109, 104, 137, 115),
                    (141, 104, 169, 115),
                    (109, 117, 137, 128),
                    (141, 117, 169, 128),
                ],
                [
                    (189, 104, 201, 128),
                    (205, 104, 235, 128),
                    (239, 104, 251, 128),
                    (0, 0, 0, 0),
                ],
            ];
            for (index, (left, top, right, bottom)) in cards.into_iter().enumerate() {
                let (left, top, right, bottom) = (
                    usize::try_from(left).expect("Snap Layout card x is non-negative"),
                    usize::try_from(top).expect("Snap Layout card y is non-negative"),
                    usize::try_from(right).expect("Snap Layout card right edge is non-negative"),
                    usize::try_from(bottom).expect("Snap Layout card bottom edge is non-negative"),
                );
                // A restrained offset shadow lifts each layout card from the
                // translucent Mica surface without making the picker feel heavy.
                fill_rounded_panel_rect(
                    &mut pixels,
                    left + 1,
                    top + 2,
                    right + 1,
                    bottom + 2,
                    8,
                    [0, 0, 0, 72],
                );
                let selected = index == snap_layout_selected_index;
                let card_frame = if selected { accent } else { frame };
                fill_rounded_panel_rect(&mut pixels, left, top, right, bottom, 7, card_frame);
                fill_rounded_panel_rect(
                    &mut pixels,
                    left + 2,
                    top + 2,
                    right - 2,
                    bottom - 2,
                    5,
                    if selected {
                        [accent[0], accent[1], accent[2], 42]
                    } else {
                        background
                    },
                );
                // A faint top-edge reflection adds depth to the card while
                // preserving the restrained, translucent Mica treatment.
                fill_rounded_panel_rect(
                    &mut pixels,
                    left + 9,
                    top + 2,
                    right - 9,
                    top + 3,
                    1,
                    [255, 255, 255, 48],
                );
                for (zone_index, (zone_left, zone_top, zone_right, zone_bottom)) in
                    layouts[index].into_iter().enumerate()
                {
                    let (zone_left, zone_top, zone_right, zone_bottom) = (
                        usize::try_from(zone_left).expect("Snap Layout zone x is non-negative"),
                        usize::try_from(zone_top).expect("Snap Layout zone y is non-negative"),
                        usize::try_from(zone_right)
                            .expect("Snap Layout zone right edge is non-negative"),
                        usize::try_from(zone_bottom)
                            .expect("Snap Layout zone bottom edge is non-negative"),
                    );
                    if zone_right > zone_left && zone_bottom > zone_top {
                        // The first zone is the initial placement target.
                        // A faint accent underlay lifts it from the miniature
                        // before its solid surface is painted.
                        if zone_index == 0 {
                            fill_rounded_panel_rect(
                                &mut pixels,
                                zone_left - 1,
                                zone_top - 1,
                                zone_right + 1,
                                zone_bottom + 1,
                                4,
                                [accent[0], accent[1], accent[2], 72],
                            );
                        }
                        // Keep future Snap Assist areas quieter so the
                        // placement hierarchy is immediately legible.
                        let zone_color = if zone_index == 0 { accent } else { tile };
                        fill_rounded_panel_rect(
                            &mut pixels,
                            zone_left,
                            zone_top,
                            zone_right,
                            zone_bottom,
                            3,
                            zone_color,
                        );
                        // Hairline separators keep adjacent miniature zones
                        // distinct at a glance, especially in the 2×2 card.
                        fill_rounded_panel_rect(
                            &mut pixels,
                            zone_left,
                            zone_top,
                            zone_right,
                            zone_top + 1,
                            1,
                            [255, 255, 255, if zone_index == 0 { 112 } else { 64 }],
                        );
                    }
                }
            }
            // Compact captions sit in each card's lower strip.
            for (label, x, y) in [
                ("50/50", 42, 87),
                ("2:1", 126, 87),
                ("1:1:1", 206, 87),
                ("2+1", 42, 137),
                ("2×2", 126, 137),
                ("1+2+1", 206, 137),
            ] {
                draw_ui_text(&mut pixels, WIDTH, HEIGHT, label, x, y, 7.0, secondary_text)?;
            }
        }
        DesktopPanelKind::AppExpose => {
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                SettingsText::OpenWindows.resolve(locale),
                24,
                38,
                13.0,
                primary_text,
            )?;
        }
        DesktopPanelKind::SystemSettings => {
            let foreground = primary_text;
            let surface = panel_surface;
            let border = subtle_border;
            fill_panel_rect(&mut pixels, 92, 48, 230, 82, surface);
            fill_panel_rect(&mut pixels, 92, 88, 230, 122, surface);
            fill_panel_rect(&mut pixels, 168, 58, 230, 82, border);
            fill_panel_rect(&mut pixels, 168, 88, 230, 112, border);
            if window_management.snap_enabled {
                fill_panel_rect(&mut pixels, 198, 62, 226, 78, accent);
                fill_panel_rect(
                    &mut pixels,
                    210,
                    64,
                    224,
                    76,
                    [accent_text[0], accent_text[1], accent_text[2], 255],
                );
            } else {
                fill_panel_rect(&mut pixels, 172, 62, 194, 78, surface);
            }
            if window_management.automatic_tiling_enabled[active_workspace] {
                fill_panel_rect(&mut pixels, 198, 92, 226, 108, accent);
                fill_panel_rect(
                    &mut pixels,
                    210,
                    94,
                    224,
                    106,
                    [accent_text[0], accent_text[1], accent_text[2], 255],
                );
            } else {
                fill_panel_rect(&mut pixels, 172, 92, 194, 108, surface);
            }
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                SettingsText::WindowTitle.resolve(locale),
                92,
                40,
                12.0,
                foreground,
            )?;
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                SettingsText::WindowManagement.resolve(locale),
                92,
                58,
                8.0,
                foreground,
            )?;
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                SettingsText::SnapEnabled.resolve(locale),
                98,
                72,
                8.0,
                foreground,
            )?;
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                SettingsText::AutomaticTilingEnabled.resolve(locale),
                98,
                102,
                8.0,
                foreground,
            )?;
            let workspace_label = format!(
                "{} {}",
                SettingsText::ActiveWorkspace.resolve(locale),
                active_workspace + 1
            );
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                &workspace_label,
                98,
                132,
                7.0,
                foreground,
            )?;
        }
        DesktopPanelKind::EmojiPicker => {
            let foreground = primary_text;
            let secondary = secondary_text;
            let secondary_rgba = [secondary[0], secondary[1], secondary[2], 255];
            let border = subtle_border;
            let field = elevated_surface;
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                "Emoji",
                24,
                34,
                13.0,
                foreground,
            )?;
            fill_panel_rect(&mut pixels, 22, 44, 234, 70, field);
            // The picker is a modal keyboard target while visible. A restrained
            // accent outline makes its search field's active focus explicit.
            let focus_accent = semantic_rgba(theme, SemanticColorRole::Focus);
            fill_panel_rect(&mut pixels, 22, 44, 234, 45, focus_accent);
            fill_panel_rect(&mut pixels, 22, 69, 234, 70, focus_accent);
            fill_panel_rect(&mut pixels, 22, 45, 23, 69, focus_accent);
            fill_panel_rect(&mut pixels, 233, 45, 234, 69, focus_accent);
            let language = locale.language_tag().split('-').next().unwrap_or("en");
            let query_placeholder = match language {
                "it" => "Cerca emoji",
                "de" => "Emoji suchen",
                "fr" => "Rechercher un emoji",
                "es" => "Buscar emoji",
                "pt" => "Pesquisar emoji",
                _ => "Search emoji",
            };
            // Keep the tail visible while typing so the insertion point
            // always corresponds to the text shown in the field.
            let visible_query: String =
                unicode_segmentation::UnicodeSegmentation::graphemes(emoji_query, true)
                    .rev()
                    .take(30)
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect();
            let query_display = if emoji_query.is_empty() {
                query_placeholder.to_owned()
            } else {
                visible_query
            };
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                &query_display,
                32,
                61,
                8.0,
                secondary,
            )?;
            // Keep the caret aligned with the visible grapheme tail and away
            // from the trailing clear affordance; no animation timer needed.
            if !emoji_query.is_empty() {
                let visible_graphemes =
                    unicode_segmentation::UnicodeSegmentation::graphemes(emoji_query, true)
                        .count()
                        .min(30);
                let caret_x = (32 + visible_graphemes as i32 * 5).min(207);
                fill_panel_rect(
                    &mut pixels,
                    caret_x as usize,
                    51,
                    (caret_x + 1) as usize,
                    64,
                    focus_accent,
                );
            }
            if !emoji_query.is_empty() {
                // A visible clear control makes search recovery discoverable
                // without requiring users to know the Backspace shortcut.
                fill_panel_rect(&mut pixels, 216, 50, 230, 64, field);
                fill_panel_rect(&mut pixels, 220, 54, 222, 56, secondary_rgba);
                fill_panel_rect(&mut pixels, 224, 54, 226, 56, secondary_rgba);
                fill_panel_rect(&mut pixels, 222, 56, 224, 58, secondary_rgba);
                fill_panel_rect(&mut pixels, 220, 58, 222, 60, secondary_rgba);
                fill_panel_rect(&mut pixels, 224, 58, 226, 60, secondary_rgba);
            }
            let results: Vec<_> =
                aurea_text_services::emoji::picker_page(emoji_query, emoji_category, emoji_recents)
                    .into_iter()
                    .map(|entry| entry.glyph)
                    .collect();
            let category_label =
                aurea_text_services::emoji::category_label(emoji_category, locale.language_tag());
            // Show a "recent" heading only when the visible twelve-cell
            // page can actually be filled by the recent history. Otherwise
            // the grid also contains catalog defaults, so keep the honest
            // category label while still placing recents first.
            let section_label =
                if emoji_query.is_empty() && emoji_category == "all" && emoji_recents.len() >= 12 {
                    match locale.language_tag().split('-').next().unwrap_or("en") {
                        "it" => "Usate di recente",
                        "de" => "Zuletzt verwendet",
                        "fr" => "Récemment utilisés",
                        "es" => "Usados recientemente",
                        "pt" => "Usados recentemente",
                        _ => "Recently used",
                    }
                } else {
                    category_label
                };
            // Compact category navigation: arrows remain mouse-operable and
            // the position indicator makes the active group discoverable.
            fill_panel_rect(&mut pixels, 18, 76, 40, 100, field);
            fill_panel_rect(&mut pixels, 216, 76, 238, 100, field);
            draw_ui_text(&mut pixels, WIDTH, HEIGHT, "<", 26, 92, 10.0, foreground)?;
            draw_ui_text(&mut pixels, WIDTH, HEIGHT, ">", 223, 92, 10.0, foreground)?;
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                section_label,
                48,
                92,
                6.6,
                foreground,
            )?;
            let category_position = aurea_desktop_api::emoji::EMOJI_CATEGORIES
                .iter()
                .position(|category| category.id == emoji_category)
                .unwrap_or(0)
                + 1;
            let category_total = aurea_desktop_api::emoji::EMOJI_CATEGORIES.len();
            fill_panel_rect(&mut pixels, 188, 81, 189, 95, border);
            let position_label = format!("{category_position:02}/{category_total:02}");
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                &position_label,
                193,
                92,
                5.0,
                secondary,
            )?;
            // Keep the hint limited to insertion until the verified Unicode
            // variant dataset is imported; do not advertise unavailable choices.
            let navigation_hint = match language {
                "it" => "Frecce: scegli · Invio: inserisci · Tab: categorie",
                "de" => "Pfeile: wählen · Enter: einfügen · Tab: Kategorien",
                "fr" => "Flèches : choisir · Entrée : insérer · Tab : catégories",
                "es" => "Flechas: elegir · Intro: insertar · Tab: categorías",
                "pt" => "Setas: escolher · Enter: inserir · Tab: categorias",
                _ => "Arrows: select · Enter: insert · Tab: categories",
            };
            use aurea_desktop_api::desktop_interaction::InputMethodAvailability;
            let input_status = match (language, input_availability) {
                ("it", InputMethodAvailability::Active) => "Pronto per inserire",
                ("it", InputMethodAvailability::Inactive) => "Seleziona un campo di testo",
                ("it", InputMethodAvailability::Unavailable) => "Inserimento non disponibile",
                ("de", InputMethodAvailability::Active) => "Bereit zum Einfügen",
                ("de", InputMethodAvailability::Inactive) => "Textfeld zum Einfügen auswählen",
                ("de", InputMethodAvailability::Unavailable) => "Einfügen nicht verfügbar",
                ("fr", InputMethodAvailability::Active) => "Prêt à insérer",
                ("fr", InputMethodAvailability::Inactive) => "Sélectionnez un champ de texte",
                ("fr", InputMethodAvailability::Unavailable) => "Insertion indisponible",
                ("es", InputMethodAvailability::Active) => "Listo para insertar",
                ("es", InputMethodAvailability::Inactive) => "Selecciona un campo de texto",
                ("es", InputMethodAvailability::Unavailable) => "Inserción no disponible",
                ("pt", InputMethodAvailability::Active) => "Pronto para inserir",
                ("pt", InputMethodAvailability::Inactive) => "Selecione um campo de texto",
                ("pt", InputMethodAvailability::Unavailable) => "Inserção indisponível",
                (_, InputMethodAvailability::Active) => "Ready to insert",
                (_, InputMethodAvailability::Inactive) => "Select a text field to insert",
                (_, InputMethodAvailability::Unavailable) => "Insertion unavailable",
            };
            let status_color = match input_availability {
                InputMethodAvailability::Active => semantic_rgb(theme, SemanticColorRole::Success),
                InputMethodAvailability::Inactive => secondary,
                InputMethodAvailability::Unavailable => {
                    semantic_rgb(theme, SemanticColorRole::Warning)
                }
            };
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                input_status,
                20,
                143,
                5.2,
                status_color,
            )?;
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                navigation_hint,
                20,
                153,
                4.8,
                secondary,
            )?;
            if results.is_empty() {
                let empty_label = match language {
                    "it" => "Nessuna emoji trovata",
                    "de" => "Keine Emoji gefunden",
                    "fr" => "Aucun emoji trouvé",
                    "es" => "No se encontraron emojis",
                    "pt" => "Nenhum emoji encontrado",
                    _ => "No matching emoji",
                };
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    empty_label,
                    32,
                    124,
                    9.0,
                    secondary,
                )?;
            } else {
                for (index, glyph) in results
                    .iter()
                    .enumerate()
                    .skip((emoji_selected_index / 12) * 12)
                    .take(12)
                {
                    let page_index = index % 12;
                    let x = 28 + (page_index % 6) * 36;
                    let y = 116 + (page_index / 6) * 28;
                    if index == emoji_selected_index {
                        // Keep the selected cell legible without placing a
                        // saturated accent slab behind the emoji artwork.
                        let selection = semantic_rgba(theme, SemanticColorRole::SoftAccent);
                        let accent = semantic_rgba(theme, SemanticColorRole::PrimaryAccent);
                        fill_panel_rect(&mut pixels, x - 5, y - 18, x + 27, y + 5, selection);
                        fill_panel_rect(&mut pixels, x - 5, y - 18, x + 27, y - 17, accent);
                        fill_panel_rect(&mut pixels, x - 5, y + 4, x + 27, y + 5, accent);
                        fill_panel_rect(&mut pixels, x - 5, y - 17, x - 4, y + 4, accent);
                        fill_panel_rect(&mut pixels, x + 26, y - 17, x + 27, y + 4, accent);
                    }
                    let displayed_glyph = if index == emoji_selected_index {
                        aurea_text_services::emoji::variants(glyph)
                            .nth(emoji_selected_variant_index)
                            .map(|variant| variant.glyph)
                            .unwrap_or(glyph)
                    } else {
                        glyph
                    };
                    draw_ui_text(
                        &mut pixels,
                        WIDTH,
                        HEIGHT,
                        displayed_glyph,
                        x as i32,
                        y as i32,
                        16.0,
                        foreground,
                    )?;
                }
            }
        }
        DesktopPanelKind::PowerConfirmation => {
            use aurea_desktop_api::power::{PowerAction, PowerRequestState};
            let foreground = primary_text;
            let secondary = secondary_text;
            let (title, question, confirm_label) = match power_confirmation {
                Some(request) => {
                    let (title, confirm_label) = match request.action {
                        PowerAction::Shutdown => (
                            SettingsText::ConfirmShutdown.resolve(locale),
                            SettingsText::PowerShutdown.resolve(locale),
                        ),
                        PowerAction::Restart => (
                            SettingsText::ConfirmRestart.resolve(locale),
                            SettingsText::PowerRestart.resolve(locale),
                        ),
                        PowerAction::Suspend => (
                            SettingsText::ConfirmSuspend.resolve(locale),
                            SettingsText::PowerSuspend.resolve(locale),
                        ),
                    };
                    let question = match request.state {
                        PowerRequestState::AwaitingConfirmation => {
                            SettingsText::ConfirmAction.resolve(locale)
                        }
                        PowerRequestState::Processing => {
                            SettingsText::PowerRequestPending.resolve(locale)
                        }
                        PowerRequestState::Accepted => {
                            SettingsText::PowerRequestAccepted.resolve(locale)
                        }
                        PowerRequestState::Cancelled => {
                            SettingsText::PowerRequestCancelled.resolve(locale)
                        }
                        PowerRequestState::Denied => {
                            SettingsText::PowerRequestDenied.resolve(locale)
                        }
                        PowerRequestState::Failed => {
                            SettingsText::PowerRequestFailed.resolve(locale)
                        }
                        PowerRequestState::Expired => {
                            SettingsText::PowerRequestExpired.resolve(locale)
                        }
                    };
                    (title, question, confirm_label)
                }
                None => (
                    SettingsText::Power.resolve(locale),
                    SettingsText::PowerUnavailable.resolve(locale),
                    SettingsText::PowerShutdown.resolve(locale),
                ),
            };
            // Spacious centered hierarchy: the Fluent glyph is composited as a
            // separate high-resolution element above this quiet neutral surface.
            draw_ui_text(&mut pixels, WIDTH, HEIGHT, title, 28, 82, 13.0, foreground)?;
            draw_ui_text(
                &mut pixels,
                WIDTH,
                HEIGHT,
                question,
                38,
                101,
                9.0,
                secondary,
            )?;
            if power_confirmation
                .is_some_and(|request| request.state == PowerRequestState::AwaitingConfirmation)
            {
                fill_panel_rect(&mut pixels, 24, 119, 124, 151, accent);
                fill_panel_rect(&mut pixels, 132, 119, 232, 151, elevated_surface);
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    confirm_label,
                    56,
                    139,
                    10.0,
                    accent_text,
                )?;
                draw_ui_text(
                    &mut pixels,
                    WIDTH,
                    HEIGHT,
                    SettingsText::Cancel.resolve(locale),
                    160,
                    139,
                    10.0,
                    foreground,
                )?;
            }
        }
        DesktopPanelKind::ContextMenu => {}
    }
    // The panel plate remains neutral; real application thumbnails are
    // composited above it by prepare_window_preview_artwork.
    ShmBufferSnapshot::from_rgba8(WIDTH as u32, HEIGHT as u32, pixels)
        .map_err(|error| format!("AureaOS overview panel is invalid: {error}"))
}

/// Builds the first real Launcher content layer without inventing app entries.
/// Search and section labels are visual scaffolding until Shell input and Quaero
/// provide live state; no result or favorite is fabricated here.
pub(super) fn launcher_content_snapshot(
    theme: DesktopTheme,
    locale: Locale,
) -> Result<ShmBufferSnapshot, String> {
    const WIDTH: usize = 256;
    const HEIGHT: usize = 192;
    let mut pixels = vec![0_u8; WIDTH * HEIGHT * 4];
    let field = semantic_rgba(theme, SemanticColorRole::ElevatedSurface);
    let border = semantic_rgba(theme, SemanticColorRole::SubtleBorder);
    let foreground = semantic_rgb(theme, SemanticColorRole::PrimaryText);
    let secondary = semantic_rgb(theme, SemanticColorRole::SecondaryText);

    // A restrained search surface spans the content width and remains legible
    // over the Colosseum photograph in both approved desktop themes.
    fill_panel_rect(&mut pixels, 18, 18, 238, 50, border);
    fill_panel_rect(&mut pixels, 19, 19, 237, 49, field);
    draw_ui_text(
        &mut pixels,
        WIDTH,
        HEIGHT,
        SettingsText::LauncherSearchPlaceholder.resolve(locale),
        29,
        39,
        8.0,
        secondary,
    )?;

    draw_ui_text(
        &mut pixels,
        WIDTH,
        HEIGHT,
        SettingsText::Favorites.resolve(locale),
        20,
        76,
        10.0,
        foreground,
    )?;
    fill_panel_rect(&mut pixels, 20, 84, 236, 85, border);
    draw_ui_text(
        &mut pixels,
        WIDTH,
        HEIGHT,
        SettingsText::AllApplications.resolve(locale),
        20,
        108,
        10.0,
        foreground,
    )?;
    fill_panel_rect(&mut pixels, 20, 116, 236, 117, border);

    ShmBufferSnapshot::from_rgba8(WIDTH as u32, HEIGHT as u32, pixels)
        .map_err(|error| format!("AureaOS Launcher content snapshot is invalid: {error}"))
}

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
