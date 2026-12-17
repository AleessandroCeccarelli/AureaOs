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
        scene: &RenderScene<'_>,
        elements: &mut Vec<AureaGlesRenderElement>,
        preview: &aurea_desktop_api::desktop::DockPreviewSnapshot,
        snapshots: &[(u64, u64, crate::render::shm_buffer::ShmBufferSnapshot)],
        visible_count: usize,
        columns: usize,
        card_width: f32,
        panel_x: f32,
        panel_y: f32,
        scale: f64,
        scheme: ColorScheme,
        theme_revision: u64,
    ) -> Result<Vec<DesktopIconTextureKey>, String> {
                let mut retained_keys = Vec::new();
                for (index, (window_id, revision, thumbnail)) in
                    snapshots.iter().take(visible_count).enumerate()
                {
                    let Some(metadata) = preview
                        .windows
                        .iter()
                        .find(|window| window.window_id == *window_id)
                    else {
                        continue;
                    };
                    let column = index % columns;
                    let row = index / columns;
                    let card_x = panel_x + PADDING + column as f32 * (card_width + GAP);
                    let card_y = panel_y + PADDING + HEADER + row as f32 * (CARD_HEIGHT + GAP);
                    let mut identity = std::collections::hash_map::DefaultHasher::new();
                    use std::hash::{Hash, Hasher};
                    window_id.hash(&mut identity);
                    metadata.title.hash(&mut identity);
                    revision.hash(&mut identity);
                    let key = DesktopIconTextureKey {
                        asset_id: "system:dock-preview-window",
                        revision: identity.finish() ^ theme_revision,
                        pixel_size: 256,
                    };
                    if let std::collections::hash_map::Entry::Vacant(entry) =
                        self.desktop_artwork_snapshots.entry(key)
                    {
                        let mut pixels = vec![0_u8; 256 * 142 * 4];
                        let fill = match scheme {
                            ColorScheme::Light => [250, 250, 250],
                            ColorScheme::Dark => [45, 45, 45],
                        };
                        for pixel in pixels.as_chunks_mut::<4>().0.iter_mut() {
                            pixel.copy_from_slice(&[fill[0], fill[1], fill[2], 245]);
                        }
                        crate::render::text::draw_ui_text(
                            &mut pixels,
                            256,
                            142,
                            &metadata.title,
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
                    if let Some(element) = self.desktop_artwork_cache.render_element(
                        &key,
                        (
                            f64::from(card_x * scale as f32),
                            f64::from(card_y * scale as f32),
                        ),
                        (
                            (f64::from(card_width) * scale).round() as i32,
                            (142.0 * scale).round() as i32,
                        ),
                        scale,
                        smithay::backend::renderer::element::Kind::Unspecified,
                    ) {
                        elements.insert(0, element.into());
                    }
                    let thumb_key = DesktopIconTextureKey {
                        asset_id: "system:dock-preview-window",
                        revision: identity.finish() ^ revision.rotate_left(17) ^ theme_revision,
                        pixel_size: thumbnail.width().max(thumbnail.height()),
                    };
                    self.desktop_artwork_cache
                        .prepare(renderer, thumb_key, thumbnail.clone())
                        .map_err(|error| format!("Dock preview thumbnail upload failed: {error}"))?;
                    retained_keys.push(thumb_key);
                    if let Some(element) = self.desktop_artwork_cache.render_element(
                        &thumb_key,
                        (
                            f64::from((card_x + 8.0) * scale as f32),
                            f64::from((card_y + 34.0) * scale as f32),
                        ),
                        (
                            (f64::from(card_width - 16.0) * scale).round() as i32,
                            (100.0 * scale).round() as i32,
                        ),
                        scale,
                        smithay::backend::renderer::element::Kind::Unspecified,
                    ) {
                        elements.insert(0, element.into());
                    }
                }
        Ok(retained_keys)
    }
}
