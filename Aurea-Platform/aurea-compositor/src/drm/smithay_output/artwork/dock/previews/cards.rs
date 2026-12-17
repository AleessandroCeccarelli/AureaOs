// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Dock preview card and thumbnail artwork.

use super::*;
use std::hash::{Hash, Hasher};

impl SmithayDrmOutput {
    pub(super) fn render_dock_preview_cards(
        &mut self,
        renderer: &mut GlesRenderer,
        elements: &mut Vec<AureaGlesRenderElement>,
        preview: &aurea_desktop_api::desktop::DockPreviewSnapshot,
        dock: aurea_desktop_api::desktop::DockPresentation,
        visible_ids: &[u64],
        snapshots: &[(u64, u64, crate::render::shm_buffer::ShmBufferSnapshot)],
        visible_count: usize,
        columns: usize,
        card_width: f32,
        panel_x: f32,
        panel_y: f32,
        motion_scale: f32,
        motion_opacity: f32,
        scale: f64,
        scheme: ColorScheme,
        theme_revision: u64,
    ) -> Result<Vec<DesktopIconTextureKey>, String> {
        const CARD_HEIGHT: f32 = 142.0;
        const GAP: f32 = 10.0;
        const PADDING: f32 = 12.0;
        const HEADER: f32 = 34.0;
        let mut retained_keys = Vec::new();
        for (index, window_id) in visible_ids.iter().take(visible_count).enumerate() {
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
            let column = index % columns;
            let row = index / columns;
            let card_x = panel_x + (PADDING + column as f32 * (card_width + GAP)) * motion_scale;
            let card_y = panel_y + (PADDING + HEADER + row as f32 * (CARD_HEIGHT + GAP)) * motion_scale;
            let mut identity = std::collections::hash_map::DefaultHasher::new();
            window_id.hash(&mut identity);
            metadata.title.hash(&mut identity);
            metadata.focused.hash(&mut identity);
            dock.surface_rgb.hash(&mut identity);
            dock.border_rgb.hash(&mut identity);
            dock.text_rgb.hash(&mut identity);
            thumbnail.map(|(revision, _)| revision).hash(&mut identity);
            let key = DesktopIconTextureKey {
                asset_id: "system:dock-preview-window",
                revision: identity.finish() ^ theme_revision,
                pixel_size: 256,
            };
            if let std::collections::hash_map::Entry::Vacant(entry) =
                self.desktop_artwork_snapshots.entry(key)
            {
                let mut pixels = vec![0_u8; 256 * 142 * 4];
                // Preview cards inherit the exact Dock surface palette
                // selected by the Shell; do not introduce a second gray scale.
                let fill = dock.surface_rgb;
                for pixel in pixels.as_chunks_mut::<4>().0.iter_mut() {
                    pixel.copy_from_slice(&[fill[0], fill[1], fill[2], 245]);
                }
                // A restrained outline identifies the focused member of a
                // multi-window group without changing the shared Dock palette.
                // The active card receives a slightly stronger keyline; all
                // other cards retain a quiet one-pixel material edge.
                let border_width = if metadata.focused { 2_usize } else { 1_usize };
                for y in 0..142_usize {
                    for x in 0..256_usize {
                        if x < border_width
                            || x >= 256 - border_width
                            || y < border_width
                            || y >= 142 - border_width
                        {
                            let offset = (y * 256 + x) * 4;
                            pixels[offset..offset + 4].copy_from_slice(&[
                                dock.border_rgb[0],
                                dock.border_rgb[1],
                                dock.border_rgb[2],
                                if metadata.focused { 255 } else { 190 },
                            ]);
                        }
                    }
                }
                // Keep window titles inside the card's visible title strip.
                // Truncate on Unicode scalar boundaries and reserve one glyph
                // for the ellipsis instead of letting long titles spill into
                // adjacent cards.
                let title = {
                    let mut characters = metadata.title.chars();
                    let prefix = characters.by_ref().take(27).collect::<String>();
                    if characters.next().is_some() {
                        format!("{prefix}…")
                    } else {
                        prefix
                    }
                };
                crate::render::text::draw_ui_text(
                    &mut pixels,
                    256,
                    142,
                    &title,
                    10,
                    22,
                    12.0,
                    dock.text_rgb,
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
                    (142.0 * f64::from(motion_scale) * scale).round() as i32,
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
                self.desktop_artwork_cache
                    .prepare(renderer, thumb_key, thumbnail.clone())
                    .map_err(|error| format!("Dock preview thumbnail upload failed: {error}"))?;
                retained_keys.push(thumb_key);
                if let Some(element) = self.desktop_artwork_cache.render_element_with_alpha(
                    &thumb_key,
                    (
                        f64::from((card_x + 8.0 * motion_scale) * scale as f32),
                        f64::from((card_y + 34.0 * motion_scale) * scale as f32),
                    ),
                    (
                        (f64::from((card_width - 16.0) * motion_scale) * scale).round() as i32,
                        (100.0 * f64::from(motion_scale) * scale).round() as i32,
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
