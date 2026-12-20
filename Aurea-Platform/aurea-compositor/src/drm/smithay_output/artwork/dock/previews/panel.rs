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
        context: DockPreviewPanelContext<'_>,
    ) -> Result<DesktopIconTextureKey, String> {
        let DockPreviewPanelContext {
            scheme,
            x: panel_x,
            y: panel_y,
            width: panel_width,
            height: panel_height,
            motion_scale,
            scale,
            surface_rgb,
            border_rgb,
            surface_opacity,
            motion_opacity,
            text_rgb,
            header_label,
        } = context;
        // Match the artwork aspect ratio to the actual panel. A fixed 4:3
        // texture stretched across a multi-column preview panel distorts both
        // the material corners and the localized header text.
        let texture_width = 256_u32;
        let texture_height = ((f64::from(texture_width) * f64::from(panel_height)
            / f64::from(panel_width.max(1.0)))
        .round()
        .clamp(64.0, 256.0)) as u32;
        let logical_radius =
            aurea_human_interfaces::resolve_radius(aurea_human_interfaces::RadiusRole::Panel)
                .expect("canonical floating-panel radius token must resolve");
        let radius_x = logical_radius * texture_width as f32 / panel_width.max(1.0);
        let radius_y = logical_radius * texture_height as f32 / panel_height.max(1.0);
        let theme_revision = match scheme {
            ColorScheme::Light => 1_u64 << 60,
            ColorScheme::Dark => 0,
        };
        let panel_key = DesktopIconTextureKey {
            asset_id: "system:dock-preview-panel",
            revision: theme_revision
                ^ {
                    use std::hash::{Hash, Hasher};
                    let mut identity = std::collections::hash_map::DefaultHasher::new();
                    header_label.hash(&mut identity);
                    text_rgb.hash(&mut identity);
                    identity.finish()
                }
                ^ dock_surface_revision(
                    surface_rgb,
                    border_rgb,
                    surface_opacity,
                    radius_x,
                    radius_y,
                    texture_width,
                    texture_height,
                ),
            pixel_size: texture_width.max(texture_height),
        };
        if let std::collections::hash_map::Entry::Vacant(entry) =
            self.desktop_artwork_snapshots.entry(panel_key)
        {
            let mut snapshot = dock_surface_snapshot(
                texture_width,
                texture_height,
                surface_rgb,
                border_rgb,
                surface_opacity,
                radius_x,
                radius_y,
            )?;
            let mut pixels = snapshot.pixels().to_vec();
            crate::render::text::draw_ui_text(
                &mut pixels,
                texture_width as usize,
                texture_height as usize,
                header_label,
                14,
                25,
                12.0,
                text_rgb,
            )?;
            snapshot = crate::render::shm_buffer::ShmBufferSnapshot::from_rgba8(
                texture_width,
                texture_height,
                pixels,
            )
            .map_err(|error| format!("Dock preview panel snapshot is invalid: {error}"))?;
            entry.insert(Some(snapshot));
        }
        let panel_snapshot = self
            .desktop_artwork_snapshots
            .get(&panel_key)
            .and_then(Option::as_ref)
            .ok_or_else(|| "Dock preview panel snapshot is unavailable".to_owned())?;
        self.desktop_artwork_cache
            .prepare(renderer, panel_key, panel_snapshot.clone())
            .map_err(|error| format!("Dock preview panel upload failed: {error}"))?;
        let shadow_key = DesktopIconTextureKey {
            asset_id: "system:dock-preview-panel-shadow",
            revision: panel_key.revision ^ 0x5052_4556_4945_5753,
            pixel_size: texture_width.max(texture_height) + 96,
        };
        if let std::collections::hash_map::Entry::Vacant(entry) =
            self.desktop_artwork_snapshots.entry(shadow_key)
        {
            entry.insert(Some(floating_panel_shadow_snapshot(
                texture_width,
                texture_height,
                radius_x,
                radius_y,
                match scheme {
                    ColorScheme::Light => DesktopTheme::Light,
                    ColorScheme::Dark => DesktopTheme::Dark,
                },
            )?));
        }
        let shadow_snapshot = self
            .desktop_artwork_snapshots
            .get(&shadow_key)
            .and_then(Option::as_ref)
            .ok_or_else(|| "Dock preview panel shadow snapshot is unavailable".to_owned())?;
        self.desktop_artwork_cache
            .prepare(renderer, shadow_key, shadow_snapshot.clone())
            .map_err(|error| format!("Dock preview panel shadow upload failed: {error}"))?;
        let padding = (48.0 * motion_scale as f64 * scale).round();
        if let Some(shadow) = self.desktop_artwork_cache.render_element_with_alpha(
            &shadow_key,
            (
                f64::from(panel_x * scale as f32) - padding,
                f64::from(panel_y * scale as f32) - padding,
            ),
            (
                (f64::from((panel_width + 96.0) * motion_scale) * scale).round() as i32,
                (f64::from((panel_height + 96.0) * motion_scale) * scale).round() as i32,
            ),
            scale,
            motion_opacity.clamp(0.0, 1.0),
            smithay::backend::renderer::element::Kind::Unspecified,
        ) {
            elements.insert(0, shadow.into());
        }
        if let Some(element) = self.desktop_artwork_cache.render_element_with_alpha(
            &panel_key,
            (
                f64::from(panel_x * scale as f32),
                f64::from(panel_y * scale as f32),
            ),
            (
                (f64::from(panel_width * motion_scale) * scale).round() as i32,
                (f64::from(panel_height * motion_scale) * scale).round() as i32,
            ),
            scale,
            motion_opacity.clamp(0.0, 1.0),
            smithay::backend::renderer::element::Kind::Unspecified,
        ) {
            elements.insert(0, element.into());
        }
        Ok(panel_key)
    }
}
