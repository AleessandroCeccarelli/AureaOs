// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Snap Assist and tiling guidance raster snapshots.

use super::*;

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
