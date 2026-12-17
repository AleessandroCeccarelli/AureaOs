// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Focused desktop presentation operations for Smithay outputs.

use super::*;

impl SmithayDrmOutput {
    pub(in crate::drm::smithay_output) fn prepare_launcher_artwork(
        &mut self,
        renderer: &mut GlesRenderer,
        scene: &RenderScene<'_>,
        target: &RenderTarget,
        elements: &mut Vec<AureaGlesRenderElement>,
    ) -> Result<(), String> {
        let presentation = scene.launcher_presentation();
        if !presentation.visible {
            return Ok(());
        }
        let progress = presentation.progress.clamp(0.0, 1.0);
        let opacity = progress;

        let dim_key = DesktopIconTextureKey {
            asset_id: "system:launcher-dimmer",
            revision: 1,
            pixel_size: 256,
        };
        if let std::collections::hash_map::Entry::Vacant(entry) =
            self.desktop_artwork_snapshots.entry(dim_key)
        {
            entry.insert(Some(panel_dimmer_snapshot()?));
        }
        let dim = self
            .desktop_artwork_snapshots
            .get(&dim_key)
            .and_then(Option::as_ref)
            .ok_or_else(|| "Launcher dimmer snapshot is unavailable".to_owned())?;
        self.desktop_artwork_cache
            .prepare(renderer, dim_key, dim.clone())
            .map_err(|error| format!("Launcher dimmer upload failed: {error}"))?;

        let output_size = (
            i32::try_from(target.width()).map_err(|_| "Output width exceeds GLES bounds")?,
            i32::try_from(target.height()).map_err(|_| "Output height exceeds GLES bounds")?,
        );
        if let Some(element) = self.desktop_artwork_cache.render_element_with_alpha(
            &dim_key,
            (0.0, 0.0),
            output_size,
            target.effective_scale(),
            opacity,
            smithay::backend::renderer::element::Kind::Unspecified,
        ) {
            elements.insert(0, element.into());
        }

        let Some(dock) = scene.dock() else {
            return Ok(());
        };
        // Launcher and Dock share the exact same shell-owned material.
        let surface_rgb = dock.surface_rgb;
        let border_rgb = dock.border_rgb;
        let surface_opacity = dock.surface_opacity;
        let scale = target.effective_scale();
        let logical_width = target.width() as f32 / scale as f32;
        let logical_height = target.height() as f32 / scale as f32;

        // The Launcher is left-anchored to the Aurea mark on the full-width
        // floating Dock. It is never centered on the display: the panel starts
        // at the mark and extends only to the right, floating above the Dock.
        let panel_width = (logical_width * 0.50).min(1280.0);
        let panel_height = (logical_height * 0.65).min(720.0);
        let panel_x = (dock.launcher_mark.x + dock.launcher_mark.width * 0.68)
            .min((logical_width - 32.0).max(0.0));
        let panel_y = (dock.launcher_mark.y + 12.0 - panel_height).max(16.0);
        let panel_width = panel_width.min((logical_width - panel_x - 16.0).max(0.0));
        let panel_height = panel_height.min((dock.launcher_mark.y + 12.0 - panel_y).max(0.0));
        if panel_width < 1.0 || panel_height < 1.0 {
            return Ok(());
        }

        // The panel scales gently from the Aurea mark; the bottom edge stays
        // visually attached to the Dock throughout the transition.
        let scale_factor = 0.94 + 0.06 * progress;
        let animated_width = panel_width * scale_factor;
        let animated_height = panel_height * scale_factor;
        // Keep the left edge fixed at the Aurea mark while the panel opens;
        // the width grows to the right rather than expanding from the center.
        let animated_x = panel_x;
        let animated_y = panel_y + panel_height - animated_height;

        let texture_width = 256_u32;
        let texture_height = 192_u32;
        // Snapshot geometry is independent from the per-frame animated
        // destination rectangle. Keeping the corner radii tied to the final
        // panel size makes the cache key stable for the whole transition.
        let radius_x = (f64::from(dock.corner_radius) * f64::from(texture_width)
            / (f64::from(panel_width) * scale)) as f32;
        let radius_y = (f64::from(dock.corner_radius) * f64::from(texture_height)
            / (f64::from(panel_height) * scale)) as f32;
        let key = DesktopIconTextureKey {
            asset_id: "system:aurea-launcher-panel",
            revision: dock_surface_revision(
                surface_rgb,
                border_rgb,
                surface_opacity,
                radius_x,
                radius_y,
                texture_width,
                texture_height,
            ),
            pixel_size: texture_width,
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
            .ok_or_else(|| "Launcher panel snapshot is unavailable".to_owned())?;
        self.desktop_artwork_cache
            .prepare(renderer, key, snapshot.clone())
            .map_err(|error| format!("Launcher panel upload failed: {error}"))?;

        // A restrained offset shadow separates the large translucent surface
        // from the wallpaper without introducing a second visual language.
        let scheme = match scene.context_menu_theme() {
            DesktopTheme::Light => ColorScheme::Light,
            DesktopTheme::Dark => ColorScheme::Dark,
        };
        let shadow_style = resolve_shadow(ElevationRole::Strong, scheme)
            .expect("canonical Launcher elevation token must resolve");
        let shadow_rgb = [
            shadow_style.color.red,
            shadow_style.color.green,
            shadow_style.color.blue,
        ];
        let shadow_opacity = f32::from(shadow_style.color.alpha) / 255.0;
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
            asset_id: "system:aurea-launcher-shadow",
            revision: shadow_revision,
            pixel_size: texture_width,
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
            .ok_or_else(|| "Launcher shadow snapshot is unavailable".to_owned())?;
        self.desktop_artwork_cache
            .prepare(renderer, shadow_key, shadow.clone())
            .map_err(|error| format!("Launcher shadow upload failed: {error}"))?;

        let shadow_location = (
            f64::from((animated_x + shadow_style.offset_x as f32) * scale as f32),
            f64::from((animated_y + shadow_style.offset_y as f32) * scale as f32),
        );
        let shadow_size = (
            (f64::from(animated_width + 12.0) * scale).round() as i32,
            (f64::from(animated_height + 12.0) * scale).round() as i32,
        );
        if let Some(element) = self.desktop_artwork_cache.render_element_with_alpha(
            &shadow_key,
            shadow_location,
            shadow_size,
            scale,
            opacity,
            smithay::backend::renderer::element::Kind::Unspecified,
        ) {
            elements.insert(0, element.into());
        }

        let location = (
            f64::from(animated_x * scale as f32),
            f64::from(animated_y * scale as f32),
        );
        let size = (
            (f64::from(animated_width) * scale).round() as i32,
            (f64::from(animated_height) * scale).round() as i32,
        );
        if let Some(element) = self.desktop_artwork_cache.render_element_with_alpha(
            &key,
            location,
            size,
            scale,
            opacity,
            smithay::backend::renderer::element::Kind::Unspecified,
        ) {
            elements.insert(0, element.into());
        }

        // The approved original Colosseum photograph is the Launcher
        // background, not a decorative badge or a newly drawn illustration.
        // It fills the complete panel behind future search and app content.
        let relief = colosseum_launcher_relief_asset(scene.context_menu_theme());
        if let Some(relief_snapshot) = self
            .desktop_artwork_snapshots
            .get(&relief.key)
            .and_then(Option::as_ref)
        {
            self.desktop_artwork_cache
                .prepare(renderer, relief.key, relief_snapshot.clone())
                .map_err(|error| format!("Colosseum Launcher background upload failed: {error}"))?;
            if let Some(element) = self.desktop_artwork_cache.render_element_with_alpha(
                &relief.key,
                location,
                size,
                scale,
                opacity * 0.38,
                smithay::backend::renderer::element::Kind::Unspecified,
            ) {
                elements.insert(0, element.into());
            }
        }

        // Render the Launcher structure above the approved Colosseum photograph.
        // This is intentionally presentation-only until Shell input and Quaero are wired.
        let locale_revision = scene
            .locale()
            .language_tag()
            .bytes()
            .fold(0_u64, |hash, byte| {
                hash.wrapping_mul(31).wrapping_add(u64::from(byte))
            });
        let content_key = DesktopIconTextureKey {
            asset_id: "system:aurea-launcher-content",
            revision: (scene.applications().revision.rotate_left(17)) ^ (locale_revision << 2)
                | match scene.context_menu_theme() {
                    DesktopTheme::Light => 1,
                    DesktopTheme::Dark => 2,
                },
            pixel_size: 256,
        };
        if let std::collections::hash_map::Entry::Vacant(entry) =
            self.desktop_artwork_snapshots.entry(content_key)
        {
            entry.insert(Some(launcher_content_snapshot(
                scene.context_menu_theme(),
                scene.locale(),
                scene.applications(),
            )?));
        }
        let content_snapshot = self
            .desktop_artwork_snapshots
            .get(&content_key)
            .and_then(Option::as_ref)
            .ok_or_else(|| "Launcher content snapshot is unavailable".to_owned())?;
        self.desktop_artwork_cache
            .prepare(renderer, content_key, content_snapshot.clone())
            .map_err(|error| format!("Launcher content upload failed: {error}"))?;
        if let Some(element) = self.desktop_artwork_cache.render_element_with_alpha(
            &content_key,
            location,
            size,
            scale,
            opacity,
            smithay::backend::renderer::element::Kind::Unspecified,
        ) {
            elements.insert(0, element.into());
        }

        // The power controls are a compact, labeled row in the Launcher's
        // lower-right corner. Their semantic order is stable across themes.
        let power_actions = [
            PowerAction::Shutdown,
            PowerAction::Restart,
            PowerAction::Suspend,
        ];
        let button_scale = scale_factor;
        let button_size = 84.0_f32 * button_scale;
        let button_gap = 10.0_f32 * button_scale;
        let button_padding = 24.0_f32 * button_scale;
        let row_width = button_size * power_actions.len() as f32
            + button_gap * (power_actions.len().saturating_sub(1)) as f32;
        let button_y = animated_y + animated_height - button_size - button_padding;
        let row_x = animated_x + animated_width - row_width - button_padding;
        for (index, action) in power_actions.into_iter().enumerate() {
            let descriptor = launcher_power_action_asset(action, scene.context_menu_theme(), scale);
            let key = descriptor.key;
            let Some(snapshot) = self
                .desktop_artwork_snapshots
                .get(&key)
                .and_then(Option::as_ref)
            else {
                continue;
            };
            self.desktop_artwork_cache
                .prepare(renderer, key, snapshot.clone())
                .map_err(|error| format!("Launcher power control upload failed: {error}"))?;
            let x = row_x + index as f32 * (button_size + button_gap);
            let button_location = (
                f64::from(x * scale as f32),
                f64::from(button_y * scale as f32),
            );
            let button_size_physical = (
                (f64::from(button_size) * scale).round() as i32,
                (f64::from(button_size) * scale).round() as i32,
            );
            if let Some(element) = self.desktop_artwork_cache.render_element_with_alpha(
                &key,
                button_location,
                button_size_physical,
                scale,
                opacity,
                smithay::backend::renderer::element::Kind::Unspecified,
            ) {
                elements.insert(0, element.into());
            }

            let label_key =
                launcher_power_label_key(action, scene.context_menu_theme(), scene.locale());
            if let std::collections::hash_map::Entry::Vacant(entry) =
                self.desktop_artwork_snapshots.entry(label_key)
            {
                entry.insert(Some(launcher_power_label_snapshot(
                    action,
                    scene.context_menu_theme(),
                    scene.locale(),
                )?));
            }
            let label_snapshot = self
                .desktop_artwork_snapshots
                .get(&label_key)
                .and_then(Option::as_ref)
                .ok_or_else(|| "Launcher power label snapshot is unavailable".to_owned())?;
            self.desktop_artwork_cache
                .prepare(renderer, label_key, label_snapshot.clone())
                .map_err(|error| format!("Launcher power label upload failed: {error}"))?;
            if let Some(element) = self.desktop_artwork_cache.render_element_with_alpha(
                &label_key,
                button_location,
                button_size_physical,
                scale,
                opacity,
                smithay::backend::renderer::element::Kind::Unspecified,
            ) {
                elements.insert(0, element.into());
            }
        }
        Ok(())
    }
}
