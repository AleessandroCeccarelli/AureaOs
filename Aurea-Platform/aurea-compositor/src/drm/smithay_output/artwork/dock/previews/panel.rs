// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Dock preview panel material and render element.

use super::*;

impl SmithayDrmOutput {
    pub(super) fn render_dock_preview_panel(
        &mut self,
        renderer: &mut GlesRenderer,
        elements: &mut Vec<AureaGlesRenderElement>,
        scheme: ColorScheme,
        panel_x: f32,
        panel_y: f32,
        panel_width: f32,
        panel_height: f32,
        scale: f64,
        surface_rgb: [u8; 3],
        border_rgb: [u8; 3],
        surface_opacity: f32,
    ) -> Result<DesktopIconTextureKey, String> {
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
        Ok(panel_key)
    }
}
