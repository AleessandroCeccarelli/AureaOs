// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Dock preview card and thumbnail artwork.

use super::*;
use std::hash::{Hash, Hasher};

const PREVIEW_CARD_THUMBNAIL_INSET: f32 = 8.0;
const PREVIEW_CARD_TITLE_STRIP_HEIGHT: f32 = 34.0;
const PREVIEW_CARD_BOTTOM_INSET: f32 = 8.0;

/// Paint a rounded card using independent texture-space radii. Preview cards
/// are rendered from a 256×142 texture, then scaled to the output's card
/// rectangle; elliptical radii preserve the same logical corner size on both
/// axes instead of stretching circular corners with the card aspect ratio.
fn fill_rounded_preview_card_rect(
    pixels: &mut [u8],
    left: usize,
    top: usize,
    right: usize,
    bottom: usize,
    radius_x: f32,
    radius_y: f32,
    color: [u8; 4],
) {
    if left >= right || top >= bottom {
        return;
    }
    let rx = radius_x.clamp(0.0, (right - left) as f32 / 2.0);
    let ry = radius_y.clamp(0.0, (bottom - top) as f32 / 2.0);
    let rx2 = (rx * rx).max(f32::EPSILON);
    let ry2 = (ry * ry).max(f32::EPSILON);
    for y in top..bottom {
        for x in left..right {
            const SAMPLES: usize = 4;
            let mut covered = 0_u32;
            for sy in 0..SAMPLES {
                for sx in 0..SAMPLES {
                    let px = x as f32 + (sx as f32 + 0.5) / SAMPLES as f32;
                    let py = y as f32 + (sy as f32 + 0.5) / SAMPLES as f32;
                    let nearest_x = if (px - left as f32) < rx {
                        left as f32 + rx
                    } else if (right as f32 - px) < rx {
                        right as f32 - rx
                    } else {
                        px
                    };
                    let nearest_y = if (py - top as f32) < ry {
                        top as f32 + ry
                    } else if (bottom as f32 - py) < ry {
                        bottom as f32 - ry
                    } else {
                        py
                    };
                    let dx = (px - nearest_x) / rx;
                    let dy = (py - nearest_y) / ry;
                    if dx * dx + dy * dy <= 1.0 {
                        covered += 1;
                    }
                }
            }
            if covered == 0 {
                continue;
            }
            let offset = (y * 256 + x) * 4;
            // Snapshots use premultiplied RGBA. Scale color and alpha by the
            // same subpixel coverage so translucent edge pixels do not leave
            // a bright fringe when composited over a dark backdrop.
            for channel in 0..3 {
                pixels[offset + channel] =
                    ((u32::from(color[channel]) * covered) / (SAMPLES * SAMPLES) as u32) as u8;
            }
            pixels[offset + 3] =
                ((u32::from(color[3]) * covered) / (SAMPLES * SAMPLES) as u32) as u8;
        }
    }
}

fn truncate_preview_label(value: &str, max_chars: usize) -> String {
    let mut characters = value.chars();
    let prefix = characters.by_ref().take(max_chars).collect::<String>();
    if characters.next().is_some() {
        format!("{prefix}…")
    } else {
        prefix
    }
}

/// Apply a small, antialiased rounded-rectangle mask to an RGBA thumbnail.
/// The radius is specified independently on each axis because the thumbnail
/// is scaled to the card's available aspect ratio at render time.
fn rounded_thumbnail_snapshot(
    thumbnail: &crate::render::shm_buffer::ShmBufferSnapshot,
    radius_x: f32,
    radius_y: f32,
) -> Result<crate::render::shm_buffer::ShmBufferSnapshot, String> {
    use crate::render::shm_buffer::ShmPixelFormat;

    let width = thumbnail.width() as usize;
    let height = thumbnail.height() as usize;
    if width == 0 || height == 0 || thumbnail.format() != ShmPixelFormat::Rgba8888 {
        return Err("Dock preview thumbnail must be a non-empty RGBA snapshot".to_owned());
    }

    let mut pixels = thumbnail.pixels().to_vec();
    let rx = radius_x.clamp(0.0, width as f32 / 2.0);
    let ry = radius_y.clamp(0.0, height as f32 / 2.0);
    if rx <= 0.0 || ry <= 0.0 {
        return crate::render::shm_buffer::ShmBufferSnapshot::from_rgba8(
            thumbnail.width(),
            thumbnail.height(),
            pixels,
        )
        .map_err(|error| format!("Dock preview thumbnail snapshot is invalid: {error}"));
    }

    // Four-by-four coverage keeps the small thumbnail corners smooth without
    // introducing a GPU mask pass or touching the captured application frame.
    const SAMPLES: usize = 4;
    let corner_x = rx;
    let corner_y = ry;
    for y in 0..height {
        for x in 0..width {
            let mut covered = 0_u32;
            for sy in 0..SAMPLES {
                for sx in 0..SAMPLES {
                    let px = x as f32 + (sx as f32 + 0.5) / SAMPLES as f32;
                    let py = y as f32 + (sy as f32 + 0.5) / SAMPLES as f32;
                    let cx = if px < corner_x {
                        corner_x
                    } else if px > width as f32 - corner_x {
                        width as f32 - corner_x
                    } else {
                        px
                    };
                    let cy = if py < corner_y {
                        corner_y
                    } else if py > height as f32 - corner_y {
                        height as f32 - corner_y
                    } else {
                        py
                    };
                    let dx = (px - cx) / corner_x;
                    let dy = (py - cy) / corner_y;
                    if dx * dx + dy * dy <= 1.0 {
                        covered += 1;
                    }
                }
            }
            let offset = (y * width + x) * 4;
            // Wayland buffer pixels are premultiplied RGBA. Apply the same
            // coverage to color and alpha to avoid bright thumbnail fringes.
            for channel in 0..4 {
                pixels[offset + channel] = ((u32::from(pixels[offset + channel]) * covered)
                    / (SAMPLES * SAMPLES) as u32) as u8;
            }
        }
    }

    crate::render::shm_buffer::ShmBufferSnapshot::from_rgba8(
        thumbnail.width(),
        thumbnail.height(),
        pixels,
    )
    .map_err(|error| format!("Dock preview thumbnail snapshot is invalid: {error}"))
}

#[cfg(test)]
mod rounded_card_tests {
    use super::*;

    #[test]
    fn rounded_card_keeps_center_and_clears_outside_corners() {
        let mut pixels = vec![0_u8; 256 * 142 * 4];
        fill_rounded_preview_card_rect(
            &mut pixels,
            0,
            0,
            256,
            142,
            24.0,
            18.0,
            [80, 120, 160, 255],
        );
        let pixel = |x: usize, y: usize| &pixels[(y * 256 + x) * 4..(y * 256 + x) * 4 + 4];
        assert_eq!(pixel(128, 71), &[80, 120, 160, 255]);
        assert_eq!(pixel(0, 0), &[0, 0, 0, 0]);
    }

    #[test]
    fn rounded_card_antialiasing_premultiplies_edge_color() {
        let mut pixels = vec![0_u8; 256 * 142 * 4];
        fill_rounded_preview_card_rect(
            &mut pixels,
            0,
            0,
            256,
            142,
            24.0,
            18.0,
            [80, 120, 160, 255],
        );
        let has_coverage_pixel = pixels.chunks_exact(4).any(|pixel| {
            pixel[3] > 0
                && pixel[3] < 255
                && pixel[0] <= 80
                && pixel[1] <= 120
                && pixel[2] <= 160
                && pixel[0] < 80
        });
        assert!(has_coverage_pixel);
    }
}

#[cfg(test)]
mod thumbnail_mask_tests {
    use super::*;
    use crate::render::shm_buffer::ShmBufferSnapshot;

    #[test]
    fn rounded_thumbnail_mask_preserves_center_and_clears_corners() {
        let pixels = vec![255_u8; 16 * 12 * 4];
        let source = ShmBufferSnapshot::from_rgba8(16, 12, pixels).unwrap();
        let masked = rounded_thumbnail_snapshot(&source, 4.0, 4.0).unwrap();
        let alpha = |x: usize, y: usize| masked.pixels()[(y * 16 + x) * 4 + 3];

        assert_eq!(alpha(0, 0), 0);
        assert_eq!(alpha(15, 0), 0);
        assert_eq!(alpha(0, 11), 0);
        assert_eq!(alpha(15, 11), 0);
        assert_eq!(alpha(8, 6), 255);
    }

    #[test]
    fn rounded_thumbnail_mask_premultiplies_antialiased_edges() {
        let pixels = vec![200_u8, 100, 50, 255].repeat(16 * 12);
        let source = ShmBufferSnapshot::from_rgba8(16, 12, pixels).unwrap();
        let masked = rounded_thumbnail_snapshot(&source, 4.0, 4.0).unwrap();
        let edge = masked
            .pixels()
            .chunks_exact(4)
            .find(|pixel| pixel[3] > 0 && pixel[3] < 255)
            .expect("rounded corner should contain antialiased edge pixels");
        assert!(edge[0].abs_diff((200_u16 * u16::from(edge[3]) / 255) as u8) <= 1);
        assert!(edge[1].abs_diff((100_u16 * u16::from(edge[3]) / 255) as u8) <= 1);
        assert!(edge[2].abs_diff((50_u16 * u16::from(edge[3]) / 255) as u8) <= 1);
    }

    #[test]
    fn rounded_thumbnail_mask_keeps_existing_transparency() {
        let mut pixels = vec![255_u8; 16 * 12 * 4];
        pixels[(6 * 16 + 8) * 4 + 3] = 96;
        let source = ShmBufferSnapshot::from_rgba8(16, 12, pixels).unwrap();
        let masked = rounded_thumbnail_snapshot(&source, 3.0, 3.0).unwrap();

        assert_eq!(masked.pixels()[(6 * 16 + 8) * 4 + 3], 96);
    }
}

impl SmithayDrmOutput {
    pub(super) fn render_dock_preview_cards(
        &mut self,
        renderer: &mut GlesRenderer,
        elements: &mut Vec<AureaGlesRenderElement>,
        preview: &aurea_desktop_api::desktop::DockPreviewSnapshot,
        surface_rgba: [u8; 4],
        border_rgba: [u8; 4],
        text_rgb: [u8; 3],
        visible_ids: &[u64],
        snapshots: &[(u64, u64, crate::render::shm_buffer::ShmBufferSnapshot)],
        card_layout: &[aurea_desktop_api::desktop::DockPresentationRect],
        panel_layout: aurea_desktop_api::desktop::DockPresentationRect,
        layout_scale: f32,
        panel_x: f32,
        panel_y: f32,
        motion_scale: f32,
        motion_opacity: f32,
        scale: f64,
        _scheme: ColorScheme,
        theme_revision: u64,
    ) -> Result<Vec<DesktopIconTextureKey>, String> {
        let mut retained_keys = Vec::new();
        for (window_id, resting_card) in visible_ids.iter().zip(card_layout.iter()) {
            let Some(metadata) = preview
                .windows
                .iter()
                .find(|window| window.window_id == *window_id)
            else {
                continue;
            };
            // Keep card geometry stable for DMA-BUF-only clients. Their
            // window remains selectable even when no SHM thumbnail exists.
            let thumbnail = snapshots
                .iter()
                .find(|(snapshot_id, _, _)| snapshot_id == window_id)
                .map(|(_, revision, image)| (*revision, image));
            // Use the canonical card rectangles from the shared panel layout.
            // Input hit targets and rendered cards therefore cannot drift apart.
            let card_x = panel_x + (resting_card.x - panel_layout.x) * motion_scale;
            let card_y = panel_y + (resting_card.y - panel_layout.y) * motion_scale;
            let card_width = resting_card.width;
            let mut identity = std::collections::hash_map::DefaultHasher::new();
            window_id.hash(&mut identity);
            preview.app_id.hash(&mut identity);
            metadata.title.hash(&mut identity);
            metadata.focused.hash(&mut identity);
            surface_rgba.hash(&mut identity);
            border_rgba.hash(&mut identity);
            text_rgb.hash(&mut identity);
            // The card raster radius is derived from its output-scaled logical width;
            // include that scale so a compact/large output cannot reuse stale artwork.
            layout_scale.to_bits().hash(&mut identity);
            thumbnail.map(|(revision, _)| revision).hash(&mut identity);
            let key = DesktopIconTextureKey {
                asset_id: "system:dock-preview-window",
                revision: identity.finish() ^ theme_revision,
                pixel_size: 256,
            };
            // Cards sit one semantic elevation below their containing panel:
            // a soft, short shadow separates each live miniature without
            // competing with the stronger panel elevation.
            let logical_radius =
                aurea_human_interfaces::resolve_radius(aurea_human_interfaces::RadiusRole::Panel)
                    .expect("canonical floating-panel radius token must resolve");
            let radius_x = logical_radius * 256.0 / card_width.max(1.0);
            let radius_y = logical_radius * 142.0 / resting_card.height.max(1.0);
            let shadow_key = DesktopIconTextureKey {
                asset_id: "system:dock-preview-card-shadow",
                revision: key.revision ^ 0x4341_5244_5348_4457,
                pixel_size: 352,
            };
            if let std::collections::hash_map::Entry::Vacant(entry) =
                self.desktop_artwork_snapshots.entry(shadow_key)
            {
                entry.insert(Some(floating_card_shadow_snapshot(
                    256,
                    142,
                    logical_radius * 256.0 / card_width.max(1.0),
                    logical_radius * 142.0 / resting_card.height.max(1.0),
                    match _scheme {
                        ColorScheme::Light => DesktopTheme::Light,
                        ColorScheme::Dark => DesktopTheme::Dark,
                    },
                )?));
            }
            let shadow_snapshot = self
                .desktop_artwork_snapshots
                .get(&shadow_key)
                .and_then(Option::as_ref)
                .ok_or_else(|| "Dock preview card shadow snapshot is unavailable".to_owned())?;
            self.desktop_artwork_cache
                .prepare(renderer, shadow_key, shadow_snapshot.clone())
                .map_err(|error| format!("Dock preview card shadow upload failed: {error}"))?;
            retained_keys.push(shadow_key);
            let shadow_padding = (48.0 * f64::from(motion_scale) * scale).round();
            if let Some(shadow) = self.desktop_artwork_cache.render_element_with_alpha(
                &shadow_key,
                (
                    f64::from(card_x * scale as f32) - shadow_padding,
                    f64::from(card_y * scale as f32) - shadow_padding,
                ),
                (
                    (f64::from((card_width + 96.0) * motion_scale) * scale).round() as i32,
                    (f64::from((resting_card.height + 96.0) * motion_scale) * scale).round() as i32,
                ),
                scale,
                motion_opacity.clamp(0.0, 1.0),
                smithay::backend::renderer::element::Kind::Unspecified,
            ) {
                elements.insert(0, shadow.into());
            }
            if let std::collections::hash_map::Entry::Vacant(entry) =
                self.desktop_artwork_snapshots.entry(key)
            {
                let mut pixels = vec![0_u8; 256 * 142 * 4];
                // Keep the focus outline optically consistent in logical pixels
                // as the shared layout scales cards down on compact outputs.
                let border_width = ((if metadata.focused { 2.0 } else { 1.0 }) * 256.0
                    / card_width.max(1.0))
                .round()
                .clamp(1.0, 6.0) as usize;
                fill_rounded_preview_card_rect(
                    &mut pixels,
                    0,
                    0,
                    256,
                    142,
                    radius_x,
                    radius_y,
                    border_rgba,
                );
                fill_rounded_preview_card_rect(
                    &mut pixels,
                    border_width,
                    border_width,
                    256 - border_width,
                    142 - border_width,
                    (radius_x - border_width as f32).max(0.0),
                    (radius_y - border_width as f32).max(0.0),
                    surface_rgba,
                );
                // Match the Windows taskbar preview hierarchy: show the
                // application name and the individual window title above the
                // live thumbnail. Both labels stay inside the card title strip.
                let app_name = preview
                    .app_id
                    .rsplit(['.', '/', '\\'])
                    .next()
                    .unwrap_or(preview.app_id.as_str())
                    .trim_end_matches(".desktop")
                    .replace(['-', '_'], " ");
                let app_name = truncate_preview_label(&app_name, 30);
                let window_title = if metadata.title.trim().is_empty() {
                    app_name.clone()
                } else {
                    truncate_preview_label(&metadata.title, 34)
                };
                crate::render::text::draw_ui_text(
                    &mut pixels,
                    256,
                    142,
                    &app_name,
                    10,
                    13,
                    9.0,
                    text_rgb,
                )?;
                crate::render::text::draw_ui_text(
                    &mut pixels,
                    256,
                    142,
                    &window_title,
                    10,
                    27,
                    11.0,
                    text_rgb,
                )?;
                entry.insert(Some(
                    crate::render::shm_buffer::ShmBufferSnapshot::from_rgba8(256, 142, pixels)
                        .map_err(|error| {
                            format!("Dock preview card snapshot is invalid: {error}")
                        })?,
                ));
            }
            let card_snapshot = self
                .desktop_artwork_snapshots
                .get(&key)
                .and_then(Option::as_ref)
                .ok_or_else(|| "Dock preview card snapshot is unavailable".to_owned())?;
            self.desktop_artwork_cache
                .prepare(renderer, key, card_snapshot.clone())
                .map_err(|error| format!("Dock preview card upload failed: {error}"))?;
            retained_keys.push(key);
            if let Some(element) = self.desktop_artwork_cache.render_element_with_alpha(
                &key,
                (
                    f64::from(card_x * scale as f32),
                    f64::from(card_y * scale as f32),
                ),
                (
                    (f64::from(card_width * motion_scale) * scale).round() as i32,
                    (f64::from(resting_card.height * motion_scale) * scale).round() as i32,
                ),
                scale,
                motion_opacity.clamp(0.0, 1.0),
                smithay::backend::renderer::element::Kind::Unspecified,
            ) {
                elements.insert(0, element.into());
            }
            if let Some((revision, thumbnail)) = thumbnail {
                let thumb_key = DesktopIconTextureKey {
                    asset_id: "system:dock-preview-window",
                    revision: identity.finish() ^ revision.rotate_left(17) ^ theme_revision,
                    pixel_size: thumbnail.width().max(thumbnail.height()),
                };
                let thumbnail_width =
                    card_width - PREVIEW_CARD_THUMBNAIL_INSET * 2.0 * layout_scale;
                let thumbnail_height = resting_card.height
                    - (PREVIEW_CARD_TITLE_STRIP_HEIGHT + PREVIEW_CARD_BOTTOM_INSET) * layout_scale;
                if let std::collections::hash_map::Entry::Vacant(entry) =
                    self.desktop_artwork_snapshots.entry(thumb_key)
                {
                    let radius_x = 5.0 * thumbnail.width() as f32 / thumbnail_width.max(1.0);
                    let radius_y = 5.0 * thumbnail.height() as f32 / thumbnail_height.max(1.0);
                    entry.insert(Some(rounded_thumbnail_snapshot(
                        thumbnail, radius_x, radius_y,
                    )?));
                }
                let thumbnail_snapshot = self
                    .desktop_artwork_snapshots
                    .get(&thumb_key)
                    .and_then(Option::as_ref)
                    .ok_or_else(|| {
                        "Dock preview rounded thumbnail snapshot is unavailable".to_owned()
                    })?;
                self.desktop_artwork_cache
                    .prepare(renderer, thumb_key, thumbnail_snapshot.clone())
                    .map_err(|error| format!("Dock preview thumbnail upload failed: {error}"))?;
                retained_keys.push(thumb_key);
                if let Some(element) = self.desktop_artwork_cache.render_element_with_alpha(
                    &thumb_key,
                    (
                        f64::from(
                            (card_x + PREVIEW_CARD_THUMBNAIL_INSET * layout_scale * motion_scale)
                                * scale as f32,
                        ),
                        f64::from(
                            (card_y
                                + PREVIEW_CARD_TITLE_STRIP_HEIGHT * layout_scale * motion_scale)
                                * scale as f32,
                        ),
                    ),
                    (
                        (f64::from(
                            (card_width - PREVIEW_CARD_THUMBNAIL_INSET * 2.0 * layout_scale)
                                * motion_scale,
                        ) * scale)
                            .round() as i32,
                        (f64::from(
                            (resting_card.height
                                - (PREVIEW_CARD_TITLE_STRIP_HEIGHT + PREVIEW_CARD_BOTTOM_INSET)
                                    * layout_scale)
                                * motion_scale,
                        ) * scale)
                            .round() as i32,
                    ),
                    scale,
                    motion_opacity.clamp(0.0, 1.0),
                    smithay::backend::renderer::element::Kind::Unspecified,
                ) {
                    elements.insert(0, element.into());
                }
            }
        }
        Ok(retained_keys)
    }
}
