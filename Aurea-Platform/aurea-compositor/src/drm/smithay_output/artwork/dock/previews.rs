// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Grouped Dock window-preview artwork and cache lifecycle.

use super::*;

impl SmithayDrmOutput {
    pub(super) fn prepare_dock_previews(
        &mut self,
        renderer: &mut GlesRenderer,
        scene: &RenderScene<'_>,
        elements: &mut Vec<AureaGlesRenderElement>,
        dock: aurea_desktop_api::desktop::DockPresentation,
        scheme: ColorScheme,
        logical_output: (f32, f32),
        scale: f64,
        running_app_ids: &[String],
        surface_rgb: [u8; 3],
        border_rgb: [u8; 3],
        surface_opacity: f32,
    ) -> Result<(), String> {
                // Render grouped application previews above the Dock. Only the exact
                // requested window IDs are captured; DMA-BUF-only windows are omitted
                // by the bounded SHM snapshot path rather than replaced with fake art.
                let Some(preview) = scene.dock_previews() else {
                    self.desktop_artwork_cache
                        .retain_asset_keys("system:dock-preview-window", &[]);
                    self.desktop_artwork_cache
                        .retain_asset_keys("system:dock-preview-panel", &[]);
                    self.desktop_artwork_snapshots.retain(|key, _| {
                        key.asset_id != "system:dock-preview-window"
                            && key.asset_id != "system:dock-preview-panel"
                    });
                    return Ok(());
                };
                let window_ids = preview
                    .windows
                    .iter()
                    .map(|window| window.window_id)
                    .collect::<Vec<_>>();
                let snapshots = scene.dock_window_preview_snapshots(&window_ids, 256, 160);
                if snapshots.is_empty() {
                    self.desktop_artwork_cache
                        .retain_asset_keys("system:dock-preview-window", &[]);
                    self.desktop_artwork_cache
                        .retain_asset_keys("system:dock-preview-panel", &[]);
                    self.desktop_artwork_snapshots.retain(|key, _| {
                        key.asset_id != "system:dock-preview-window"
                            && key.asset_id != "system:dock-preview-panel"
                    });
                    return Ok(());
                }
        
                const CARD_WIDTH: f32 = 208.0;
                const CARD_HEIGHT: f32 = 142.0;
                const GAP: f32 = 10.0;
                const PADDING: f32 = 12.0;
                const HEADER: f32 = 34.0;
                const EDGE: f32 = 12.0;
                const PANEL_GAP: f32 = 12.0;
                let output_width = logical_output.0;
                let output_height = logical_output.1;
                let available_width = output_width - EDGE * 2.0 - PADDING * 2.0;
                let card_width = CARD_WIDTH.min(available_width);
                if card_width < 120.0 {
                    return Ok(());
                }
                let visible_count = snapshots.len().min(8);
                let columns = (((available_width + GAP) / (card_width + GAP)).floor() as usize)
                    .max(1)
                    .min(visible_count);
                let rows = visible_count.div_ceil(columns);
                let panel_width =
                    PADDING * 2.0 + columns as f32 * card_width + columns.saturating_sub(1) as f32 * GAP;
                let panel_height = PADDING * 2.0
                    + HEADER
                    + rows as f32 * CARD_HEIGHT
                    + rows.saturating_sub(1) as f32 * GAP;
                let anchor_x = running_app_ids
                    .iter()
                    .position(|app_id| app_id == &preview.app_id)
                    .and_then(|index| dock.running_application_icon_rect(index, running_app_ids.len(), 0.0))
                    .map(|rect| rect.x + rect.width / 2.0)
                    .unwrap_or(output_width / 2.0);
                let panel_x = (anchor_x - panel_width / 2.0)
                    .clamp(EDGE, (output_width - EDGE - panel_width).max(EDGE));
                let panel_y = dock.surface.y - PANEL_GAP - panel_height;
                if panel_y < EDGE || panel_y + panel_height > output_height {
                    return Ok(());
                }
        
                let theme_revision = match scheme {
                    ColorScheme::Light => 1_u64 << 60,
                    ColorScheme::Dark => 0,
                };
                let panel_key = DesktopIconTextureKey {
                    asset_id: "system:dock-preview-panel",
                    revision: theme_revision
                        ^ dock_surface_revision(
                            surface_rgb,
                            border_rgb,
                            surface_opacity,
                            18.0,
                            18.0,
                            256,
                            192,
                        ),
                    pixel_size: 256,
                };
                if let std::collections::hash_map::Entry::Vacant(entry) =
                    self.desktop_artwork_snapshots.entry(panel_key)
                {
                    entry.insert(Some(dock_surface_snapshot(
                        256,
                        192,
                        surface_rgb,
                        border_rgb,
                        surface_opacity,
                        18.0,
                        18.0,
                    )?));
                }
                let panel_snapshot = self
                    .desktop_artwork_snapshots
                    .get(&panel_key)
                    .and_then(Option::as_ref)
                    .ok_or_else(|| "Dock preview panel snapshot is unavailable".to_owned())?;
                self.desktop_artwork_cache
                    .prepare(renderer, panel_key, panel_snapshot.clone())
                    .map_err(|error| format!("Dock preview panel upload failed: {error}"))?;
                if let Some(element) = self.desktop_artwork_cache.render_element(
                    &panel_key,
                    (
                        f64::from(panel_x * scale as f32),
                        f64::from(panel_y * scale as f32),
                    ),
                    (
                        (f64::from(panel_width) * scale).round() as i32,
                        (f64::from(panel_height) * scale).round() as i32,
                    ),
                    scale,
                    smithay::backend::renderer::element::Kind::Unspecified,
                ) {
                    elements.insert(0, element.into());
                }
        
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
                self.desktop_artwork_cache
                    .retain_asset_keys("system:dock-preview-window", &retained_keys);
                self.desktop_artwork_cache
                    .retain_asset_keys("system:dock-preview-panel", &[panel_key]);
                self.desktop_artwork_snapshots.retain(|key, _| {
                    key.asset_id != "system:dock-preview-window" || retained_keys.contains(key)
                });
                Ok(())
    }
}
