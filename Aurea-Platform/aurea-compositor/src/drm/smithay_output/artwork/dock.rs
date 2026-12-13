// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Dock-specific GLES artwork presentation.

use aurea_desktop_api::appearance::ColorScheme;
use aurea_human_interfaces::{ElevationRole, SymbolName, SymbolVariant, resolve_shadow};

use super::*;

impl SmithayDrmOutput {
    /// Composes the neutral floating Dock plate above windows and below the pointer.
    ///
    /// The plate is rasterized into a small renderer-owned RGBA snapshot and
    /// uploaded through the existing GLES artwork cache. Its geometry remains
    /// output-local and is scaled using the active output's effective scale.
    pub(in crate::drm::smithay_output) fn prepare_dock_artwork(
        &mut self,
        renderer: &mut GlesRenderer,
        scene: &RenderScene<'_>,
        target: &RenderTarget,
        elements: &mut Vec<AureaGlesRenderElement>,
    ) -> Result<(), String> {
        let Some(dock) = scene.dock() else {
            return Ok(());
        };
        // The shell's immutable presentation snapshot is the sole source of
        // material values. The compositor must never infer or override theme.
        let surface_rgb = dock.surface_rgb;
        let border_rgb = dock.border_rgb;
        let surface_opacity = dock.surface_opacity;
        let scheme = match scene.context_menu_theme() {
            DesktopTheme::Light => ColorScheme::Light,
            DesktopTheme::Dark => ColorScheme::Dark,
        };
        let shadow_style = resolve_shadow(ElevationRole::Soft, scheme)
            .expect("canonical Dock shadow token must resolve");
        let shadow_rgb = [
            shadow_style.color.red,
            shadow_style.color.green,
            shadow_style.color.blue,
        ];
        let shadow_opacity = f32::from(shadow_style.color.alpha) / 255.0;
        let motion = scene.dock_motion();
        if !motion.visible {
            return Ok(());
        }
        let motion_alpha = motion.progress.clamp(0.0, 1.0);
        let offset_y = f64::from(motion.offset_y);
        let scale = target.effective_scale();
        let logical_output = (
            target.width() as f32 / scale as f32,
            target.height() as f32 / scale as f32,
        );
        if !dock.visible || !dock.is_valid(logical_output) {
            return Ok(());
        }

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
        // The first-pass quick-launch row uses AureaOS's shared Fluent
        // symbol catalog. Icons are theme-aware, output-density aware and
        // loaded from the same prevalidated RGBA artwork cache as the rest
        // of the desktop.
        let quick_launch_symbols = [
            SymbolName::AppStore,
            SymbolName::Folder,
            SymbolName::Globe,
            SymbolName::Mail,
        ];
        let icon_size = 30.0_f64 * scale;
        let icon_gap = 18.0_f64 * scale;
        let first_icon_x = 112.0_f64 * scale;
        let icon_y =
            (f64::from(dock.surface.y) + (f64::from(dock.surface.height) - 30.0) / 2.0 + offset_y)
                * scale;
        for (index, symbol) in quick_launch_symbols.into_iter().enumerate() {
            let descriptor = fluent_symbol_asset(
                symbol,
                SymbolVariant::Regular,
                scene.context_menu_theme(),
                scale,
            );
            let Some(snapshot) = self
                .desktop_artwork_snapshots
                .get(&descriptor.key)
                .and_then(Option::as_ref)
            else {
                continue;
            };
            self.desktop_artwork_cache
                .prepare(renderer, descriptor.key, snapshot.clone())
                .map_err(|error| format!("Dock quick-launch symbol upload failed: {error}"))?;
            let x = first_icon_x + index as f64 * (icon_size + icon_gap);
            if let Some(element) = self.desktop_artwork_cache.render_element_with_alpha(
                &descriptor.key,
                (x, icon_y),
                (icon_size.round() as i32, icon_size.round() as i32),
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
