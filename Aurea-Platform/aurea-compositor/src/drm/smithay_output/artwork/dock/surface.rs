// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Dock plate, shadow and Launcher mark artwork.

use super::*;
use aurea_human_interfaces::{ElevationRole, resolve_shadow};

impl SmithayDrmOutput {
    pub(super) fn prepare_dock_surface(
        &mut self,
        renderer: &mut GlesRenderer,
        elements: &mut Vec<AureaGlesRenderElement>,
        dock: aurea_desktop_api::desktop::DockPresentation,
        scale: f64,
        offset_y: f64,
        motion_alpha: f32,
        surface_rgb: [u8; 3],
        border_rgb: [u8; 3],
        surface_opacity: f32,
        scheme: ColorScheme,
    ) -> Result<(), String> {
        let shadow_style = resolve_shadow(ElevationRole::Soft, scheme)
    .expect("canonical Dock shadow token must resolve");
        let render_width = (f64::from(dock.surface.width) * scale)
            .round()
            .clamp(1.0, 8192.0) as u32;
        let render_height = (f64::from(dock.surface.height) * scale)
            .round()
            .clamp(1.0, 1024.0) as u32;
        // The shared artwork cache is intentionally bounded to 256px assets.
        // Stretch a compact strip across the output while compensating its
        // horizontal corner radius so the final logical radius stays circular.
        let texture_width = 256_u32;
        let texture_height = render_height.clamp(1, 256);
        let radius_x = (f64::from(dock.corner_radius) * scale * f64::from(texture_width)
            / f64::from(render_width)) as f32;
        let radius_y = (f64::from(dock.corner_radius) * scale * f64::from(texture_height)
            / f64::from(render_height)) as f32;
        let key = DesktopIconTextureKey {
            asset_id: "system:aurea-dock-surface",
            revision: dock_surface_revision(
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
            self.desktop_artwork_snapshots.entry(key)
        {
            entry.insert(Some(dock_surface_snapshot(
                texture_width,
                texture_height,
                surface_rgb,
                border_rgb,
                surface_opacity,
                radius_x,
                radius_y,
            )?));
        }
        let snapshot = self
            .desktop_artwork_snapshots
            .get(&key)
            .and_then(Option::as_ref)
            .ok_or_else(|| "AureaOS Dock surface snapshot is unavailable".to_owned())?;
        self.desktop_artwork_cache
            .prepare(renderer, key, snapshot.clone())
            .map_err(|error| format!("AureaOS Dock surface upload failed: {error}"))?;

        // A soft offset shadow gives the floating Dock the same depth
        // language as the Launcher without introducing a separate material.
        let shadow_revision = dock_surface_revision(
            shadow_rgb,
            shadow_rgb,
            shadow_opacity,
            radius_x,
            radius_y,
            texture_width,
            texture_height,
        );
        let shadow_key = DesktopIconTextureKey {
            asset_id: "system:aurea-dock-shadow",
            revision: shadow_revision,
            pixel_size: texture_width.max(texture_height),
        };
        if let std::collections::hash_map::Entry::Vacant(entry) =
            self.desktop_artwork_snapshots.entry(shadow_key)
        {
            entry.insert(Some(dock_surface_snapshot(
                texture_width,
                texture_height,
                shadow_rgb,
                shadow_rgb,
                shadow_opacity,
                radius_x,
                radius_y,
            )?));
        }
        let shadow = self
            .desktop_artwork_snapshots
            .get(&shadow_key)
            .and_then(Option::as_ref)
            .ok_or_else(|| "AureaOS Dock shadow snapshot is unavailable".to_owned())?;
        self.desktop_artwork_cache
            .prepare(renderer, shadow_key, shadow.clone())
            .map_err(|error| format!("AureaOS Dock shadow upload failed: {error}"))?;
        let shadow_location = (
            f64::from((dock.surface.x + shadow_style.offset_x as f32) * scale as f32),
            f64::from(
                (dock.surface.y + shadow_style.offset_y as f32) * scale as f32
                    + (offset_y * scale) as f32,
            ),
        );
        let shadow_size = (
            i32::try_from(render_width + 8).map_err(|_| "Dock shadow width exceeds GLES bounds")?,
            i32::try_from(render_height + 8)
                .map_err(|_| "Dock shadow height exceeds GLES bounds")?,
        );
        if let Some(element) = self.desktop_artwork_cache.render_element_with_alpha(
            &shadow_key,
            shadow_location,
            shadow_size,
            scale,
            motion_alpha,
            smithay::backend::renderer::element::Kind::Unspecified,
        ) {
            elements.insert(0, element.into());
        }

        let location = (
            f64::from(dock.surface.x) * scale,
            (f64::from(dock.surface.y) + offset_y) * scale,
        );
        let size = (
            i32::try_from(render_width).map_err(|_| "Dock surface width exceeds GLES bounds")?,
            i32::try_from(render_height).map_err(|_| "Dock surface height exceeds GLES bounds")?,
        );
        if let Some(element) = self.desktop_artwork_cache.render_element_with_alpha(
            &key,
            location,
            size,
            scale,
            motion_alpha,
            smithay::backend::renderer::element::Kind::Unspecified,
        ) {
            // Smithay consumes front-to-back elements. Insert before windows;
            // the cursor is inserted later and remains the topmost element.
            elements.insert(0, element.into());
        }

        // Five permanent favorite sockets sit inside a visibly recessed
        // Fluent-style well. Empty sockets remain empty until real apps are
        // installed and pinned; no placeholder glyphs are manufactured.
        let well = dock.quick_launch_well_rect();
        let well_width = 256_u32;
        let well_height = (f64::from(well.height) * scale).round().clamp(1.0, 256.0) as u32;
        let well_key = DesktopIconTextureKey {
            asset_id: "system:aurea-dock-favorite-well",
            revision: dock_surface_revision(
                surface_rgb,
                border_rgb,
                surface_opacity,
                well.width,
                well.height,
                well_width,
                well_height,
            ),
            pixel_size: well_width.max(well_height),
        };
        if let std::collections::hash_map::Entry::Vacant(entry) =
            self.desktop_artwork_snapshots.entry(well_key)
        {
            let mut pixels = vec![0_u8; (well_width * well_height * 4) as usize];
            let radius = well_height as f32 / 2.0;
            for y in 0..well_height {
                for x in 0..well_width {
                    let px = x as f32;
                    let py = y as f32;
                    let nearest_x = px.clamp(radius, well_width as f32 - radius);
                    let dx = px - nearest_x;
                    let dy = py - radius;
                    if dx * dx + dy * dy > radius * radius {
                        continue;
                    }
                    let edge = y == 0 || y + 1 == well_height
                        || (x < well_height / 2 && dx * dx + dy * dy > (radius - 1.5).powi(2))
                        || (x + well_height / 2 >= well_width
                            && dx * dx + dy * dy > (radius - 1.5).powi(2));
                    let inset = if scheme == ColorScheme::Light { 26_u8 } else { 22_u8 };
                    let shade = if edge { 0_u8 } else { inset };
                    let offset = ((y * well_width + x) * 4) as usize;
                    for channel in 0..3 {
                        pixels[offset + channel] = surface_rgb[channel].saturating_sub(shade);
                    }
                    pixels[offset + 3] = if edge { 170 } else { 205 };
                }
            }
            // Five shallow circular sockets make the available positions
            // immediately legible without drawing fake application icons.
            for center_x in [29.0_f32, 75.0, 121.0, 167.0, 213.0] {
                let center_y = well_height as f32 / 2.0;
                for y in 0..well_height {
                    for x in 0..well_width {
                        let distance = ((x as f32 - center_x).powi(2)
                            + (y as f32 - center_y).powi(2)).sqrt();
                        if distance > 15.0 {
                            continue;
                        }
                        let offset = ((y * well_width + x) * 4) as usize;
                        let rim = distance >= 12.8;
                        let lift = if rim {
                            if scheme == ColorScheme::Light { 12_u8 } else { 18_u8 }
                        } else if scheme == ColorScheme::Light {
                            34_u8
                        } else {
                            10_u8
                        };
                        for channel in 0..3 {
                            pixels[offset + channel] = if rim {
                                surface_rgb[channel].saturating_sub(lift)
                            } else {
                                surface_rgb[channel].saturating_sub(lift)
                            };
                        }
                        pixels[offset + 3] = if rim { 220 } else { 170 };
                    }
                }
            }
            entry.insert(Some(
                crate::render::shm_buffer::ShmBufferSnapshot::from_rgba8(
                    well_width, well_height, pixels,
                )
                .map_err(|error| format!("Dock favorite well snapshot is invalid: {error}"))?,
            ));
        }
        let well_snapshot = self.desktop_artwork_snapshots
            .get(&well_key)
            .and_then(Option::as_ref)
            .ok_or_else(|| "Dock favorite well snapshot is unavailable".to_owned())?;
        self.desktop_artwork_cache
            .prepare(renderer, well_key, well_snapshot.clone())
            .map_err(|error| format!("Dock favorite well upload failed: {error}"))?;
        if let Some(element) = self.desktop_artwork_cache.render_element_with_alpha(
            &well_key,
            (
                f64::from(well.x) * scale,
                (f64::from(well.y) + offset_y) * scale,
            ),
            (
                (f64::from(well.width) * scale).round() as i32,
                (f64::from(well.height) * scale).round() as i32,
            ),
            scale,
            motion_alpha,
            smithay::backend::renderer::element::Kind::Unspecified,
        ) {
            elements.insert(0, element.into());
        }

        let mark = aurea_launcher_mark_asset(scale);
        if let Some(snapshot) = self
            .desktop_artwork_snapshots
            .get(&mark.key)
            .and_then(Option::as_ref)
        {
            self.desktop_artwork_cache
                .prepare(renderer, mark.key, snapshot.clone())
                .map_err(|error| format!("AureaOS launcher mark upload failed: {error}"))?;
            let mark_location = (
                f64::from(dock.launcher_mark.x) * scale,
                (f64::from(dock.launcher_mark.y) + offset_y) * scale,
            );
            let mark_size = (
                (f64::from(dock.launcher_mark.width) * scale).round() as i32,
                (f64::from(dock.launcher_mark.height) * scale).round() as i32,
            );
            if let Some(element) = self.desktop_artwork_cache.render_element_with_alpha(
                &mark.key,
                mark_location,
                mark_size,
                scale,
                motion_alpha,
                smithay::backend::renderer::element::Kind::Unspecified,
            ) {
                elements.insert(0, element.into());
            }
        }
        Ok(())
    }
}
