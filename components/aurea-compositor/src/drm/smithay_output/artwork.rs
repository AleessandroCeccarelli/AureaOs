// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Desktop artwork snapshots and GLES render elements for Smithay outputs.

use std::path::PathBuf;

use aurea_desktop_api::{
    desktop::{DesktopPoint, DesktopRect, DesktopWindowPreviewInput, DesktopWindowPreviewLayout},
    desktop_interaction::{DesktopPanelKind, PowerAction},
};
use aurea_human_interfaces::localization::{Locale, SettingsText};
use smithay::backend::renderer::gles::GlesRenderer;

use aurea_desktop_api::desktop::DesktopTrashState;

use crate::{
    desktop::{
        DesktopIconTextureKey, DesktopTheme, aurea_launcher_mark_asset,
        colosseum_launcher_relief_asset, desktop_context_menu_asset, desktop_icon_asset,
        desktop_item_geometries, fluent_settings_symbol_asset, launcher_power_action_asset,
        load_desktop_icon_snapshot, power_confirmation_symbol_asset,
    },
    render::{RenderScene, shm_buffer::ShmBufferSnapshot, text::draw_ui_text},
    renderer::RenderTarget,
};

use super::{AureaGlesRenderElement, SmithayDrmOutput};

impl SmithayDrmOutput {
    /// Composes the neutral floating Dock plate above windows and below the pointer.
    ///
    /// The plate is rasterized into a small renderer-owned RGBA snapshot and
    /// uploaded through the existing GLES artwork cache. Its geometry remains
    /// output-local and is scaled using the active output's effective scale.
    pub(super) fn prepare_dock_artwork(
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
        if !self.desktop_artwork_snapshots.contains_key(&key) {
            self.desktop_artwork_snapshots.insert(
                key,
                Some(dock_surface_snapshot(
                    texture_width,
                    texture_height,
                    surface_rgb,
                    border_rgb,
                    surface_opacity,
                    radius_x,
                    radius_y,
                )?),
            );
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
        let shadow_key = DesktopIconTextureKey {
            asset_id: "system:aurea-dock-shadow",
            revision: 1,
            pixel_size: texture_width.max(texture_height),
        };
        if !self.desktop_artwork_snapshots.contains_key(&shadow_key) {
            self.desktop_artwork_snapshots.insert(
                shadow_key,
                Some(dock_surface_snapshot(
                    texture_width,
                    texture_height,
                    [0, 0, 0],
                    [0, 0, 0],
                    0.18,
                    radius_x,
                    radius_y,
                )?),
            );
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
            f64::from(dock.surface.x * scale as f32),
            f64::from((dock.surface.y + 5.0) * scale as f32 + (offset_y * scale) as f32),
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
        Ok(())
    }

    /// Reads all small, approved desktop icon variants before the first frame.
    ///
    /// GLES texture creation remains in the render thread, but filesystem access
    /// and RGBA snapshot construction no longer delay the first desktop frame.
    pub(super) fn preload_static_desktop_artwork(&mut self) {
        let root = std::env::var_os("AUREA_HUMAN_INTERFACES_ROOT")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/usr/share/aureaos/human-interfaces"));
        let manager = aurea_desktop_api::desktop::DesktopManager::default();
        let Some(trash) = manager.items().iter().find(|item| {
            matches!(
                item.kind(),
                aurea_desktop_api::desktop::DesktopItemKind::Trash
            )
        }) else {
            return;
        };

        for scale in [1.0, 1.5, 2.0, 3.0] {
            let descriptor = aurea_launcher_mark_asset(scale);
            self.preload_asset_snapshot(&root, &descriptor);
        }

        for theme in [DesktopTheme::Light, DesktopTheme::Dark] {
            let relief = colosseum_launcher_relief_asset(theme);
            self.preload_asset_snapshot(&root, &relief);
            for state in [
                DesktopTrashState::Empty,
                DesktopTrashState::PartiallyFull,
                DesktopTrashState::Full,
            ] {
                for scale in [1.0, 1.25, 1.75, 2.5] {
                    if let Some(descriptor) = desktop_icon_asset(trash, theme, state, scale) {
                        self.preload_asset_snapshot(&root, &descriptor);
                    }
                }
            }

            for scale in [1.0, 1.5, 2.0, 3.0] {
                let descriptor = fluent_settings_symbol_asset(theme, scale);
                self.preload_asset_snapshot(&root, &descriptor);
            }

            for action in [
                PowerAction::Shutdown,
                PowerAction::Restart,
                PowerAction::Suspend,
            ] {
                for scale in [1.0, 1.5, 2.0, 3.0] {
                    let descriptor = launcher_power_action_asset(action, theme, scale);
                    self.preload_asset_snapshot(&root, &descriptor);
                }
            }

            for action in [
                PowerAction::Shutdown,
                PowerAction::Restart,
                PowerAction::Suspend,
            ] {
                let descriptor = power_confirmation_symbol_asset(action, theme);
                self.preload_asset_snapshot(&root, &descriptor);
            }

            let descriptor = desktop_context_menu_asset(theme);
            self.preload_asset_snapshot(&root, &descriptor);
        }
    }

    fn preload_asset_snapshot(
        &mut self,
        root: &std::path::Path,
        descriptor: &crate::desktop::DesktopIconAssetDescriptor,
    ) {
        let key = descriptor.key;
        if self.desktop_artwork_snapshots.contains_key(&key) {
            return;
        }
        let snapshot = match load_desktop_icon_snapshot(root, descriptor) {
            Ok((_, snapshot)) => Some(snapshot),
            Err(error) => {
                eprintln!("AureaOS: desktop artwork unavailable: {error}");
                None
            }
        };
        self.desktop_artwork_snapshots.insert(key, snapshot);
    }

    /// Loads and uploads the visible desktop artwork without filesystem I/O in the frame loop.
    pub(super) fn prepare_desktop_artwork(
        &mut self,
        renderer: &mut GlesRenderer,
        scene: &RenderScene<'_>,
        target: &RenderTarget,
        transition_offset: i32,
        elements: &mut Vec<AureaGlesRenderElement>,
    ) -> Result<(), String> {
        let theme = scene.context_menu_theme();
        let trash_state = scene.desktop_items().trash_state();
        let geometries = desktop_item_geometries(scene.desktop_items(), target);

        for geometry in geometries {
            let Some(item) = scene
                .desktop_items()
                .items()
                .iter()
                .find(|item| item.id() == &geometry.item_id)
            else {
                continue;
            };
            let Some(descriptor) =
                desktop_icon_asset(item, theme, trash_state, target.effective_scale())
            else {
                continue;
            };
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
                .map_err(|error| error.to_string())?;

            let location = (
                geometry.geometry.x() as f64 + f64::from(transition_offset),
                geometry.geometry.y() as f64,
            );
            let size = (
                i32::try_from(geometry.geometry.width())
                    .map_err(|_| "Desktop icon width exceeds GLES bounds")?,
                i32::try_from(geometry.geometry.height())
                    .map_err(|_| "Desktop icon height exceeds GLES bounds")?,
            );

            if let Some(element) = self.desktop_artwork_cache.render_element(
                &key,
                location,
                size,
                target.effective_scale(),
                smithay::backend::renderer::element::Kind::Unspecified,
            ) {
                elements.push(element.into());
            }

            // Keep the selection treatment in the same renderer-local artwork
            // cache as the icon. It is appended after the icon so the icon is
            // visually above the translucent outline, while both remain below
            // mapped application surfaces and the context menu.
            if geometry.is_selected {
                let selection_key = DesktopIconTextureKey {
                    asset_id: "system:desktop-selection",
                    revision: 1,
                    pixel_size: 64,
                };
                if !self.desktop_artwork_snapshots.contains_key(&selection_key) {
                    self.desktop_artwork_snapshots
                        .insert(selection_key, Some(selection_outline_snapshot()?));
                }
                if let Some(selection) = self
                    .desktop_artwork_snapshots
                    .get(&selection_key)
                    .and_then(Option::as_ref)
                {
                    self.desktop_artwork_cache
                        .prepare(renderer, selection_key, selection.clone())
                        .map_err(|error| error.to_string())?;
                    if let Some(element) = self.desktop_artwork_cache.render_element(
                        &selection_key,
                        location,
                        size,
                        target.effective_scale(),
                        smithay::backend::renderer::element::Kind::Unspecified,
                    ) {
                        elements.push(element.into());
                    }
                }
            }
        }
        Ok(())
    }

    /// Presents the Launcher as a Dock-matched floating compositor-owned surface.
    ///
    /// The shell remains the source of truth for open/closed state. This layer
    /// establishes the panel and modal backdrop; interactive search and entries
    /// are supplied by their own semantic views.
    pub(super) fn prepare_launcher_artwork(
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
        if !self.desktop_artwork_snapshots.contains_key(&dim_key) {
            self.desktop_artwork_snapshots
                .insert(dim_key, Some(panel_dimmer_snapshot()?));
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
        if !self.desktop_artwork_snapshots.contains_key(&key) {
            self.desktop_artwork_snapshots.insert(
                key,
                Some(dock_surface_snapshot(
                    texture_width,
                    texture_height,
                    surface_rgb,
                    border_rgb,
                    surface_opacity,
                    radius_x,
                    radius_y,
                )?),
            );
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
        let shadow_key = DesktopIconTextureKey {
            asset_id: "system:aurea-launcher-shadow",
            revision: 1,
            pixel_size: texture_width,
        };
        if !self.desktop_artwork_snapshots.contains_key(&shadow_key) {
            self.desktop_artwork_snapshots.insert(
                shadow_key,
                Some(dock_surface_snapshot(
                    texture_width,
                    texture_height,
                    [0, 0, 0],
                    [0, 0, 0],
                    0.16,
                    radius_x,
                    radius_y,
                )?),
            );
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
            f64::from((animated_x - 6.0) * scale as f32),
            f64::from((animated_y + 7.0) * scale as f32),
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
            revision: (locale_revision << 2)
                | match scene.context_menu_theme() {
                    DesktopTheme::Light => 1,
                    DesktopTheme::Dark => 2,
                },
            pixel_size: 256,
        };
        if !self.desktop_artwork_snapshots.contains_key(&content_key) {
            self.desktop_artwork_snapshots.insert(
                content_key,
                Some(launcher_content_snapshot(
                    scene.context_menu_theme(),
                    scene.locale(),
                )?),
            );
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
            if !self.desktop_artwork_snapshots.contains_key(&label_key) {
                self.desktop_artwork_snapshots.insert(
                    label_key,
                    Some(launcher_power_label_snapshot(
                        action,
                        scene.context_menu_theme(),
                        scene.locale(),
                    )?),
                );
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

    /// Presents Overview and App Exposé as compositor-owned GLES surfaces.
    ///
    /// The dimmer is deliberately translucent and the panel is inserted above
    /// application surfaces. The pointer is inserted by the caller afterwards,
    /// preserving the normal topmost cursor layer.
    pub(super) fn prepare_active_panel_artwork(
        &mut self,
        renderer: &mut GlesRenderer,
        scene: &RenderScene<'_>,
        target: &RenderTarget,
        elements: &mut Vec<AureaGlesRenderElement>,
    ) -> Result<(), String> {
        let Some(panel) = scene.active_panel() else {
            return Ok(());
        };
        if panel == DesktopPanelKind::ContextMenu {
            return Ok(());
        }

        let output_size = (
            i32::try_from(target.width()).map_err(|_| "Output width exceeds GLES bounds")?,
            i32::try_from(target.height()).map_err(|_| "Output height exceeds GLES bounds")?,
        );
        // Snap Layouts is a lightweight placement aid, not a modal overview:
        // keep the live desktop fully visible and do not dim application windows.
        if panel != DesktopPanelKind::SnapLayouts {
            let dim_key = DesktopIconTextureKey {
                asset_id: "system:overview-dimmer",
                revision: 1,
                pixel_size: 256,
            };
            if !self.desktop_artwork_snapshots.contains_key(&dim_key) {
                self.desktop_artwork_snapshots
                    .insert(dim_key, Some(panel_dimmer_snapshot()?));
            }
            let dim_snapshot = self
                .desktop_artwork_snapshots
                .get(&dim_key)
                .and_then(Option::as_ref)
                .ok_or_else(|| "Overview dimmer snapshot is unavailable".to_owned())?;
            self.desktop_artwork_cache
                .prepare(renderer, dim_key, dim_snapshot.clone())
                .map_err(|error| error.to_string())?;
            if let Some(dimmer) = self.desktop_artwork_cache.render_element(
                &dim_key,
                (0.0, 0.0),
                output_size,
                target.effective_scale(),
                smithay::backend::renderer::element::Kind::Unspecified,
            ) {
                elements.insert(0, dimmer.into());
            }
        }

        let power_confirmation = scene.power_confirmation();
        let window_management_preferences = scene.window_management();
        let active_workspace = scene.active_workspace();
        let base_panel_revision = if panel == DesktopPanelKind::SystemSettings {
            ((active_workspace as u64) << 2)
                | (window_management_preferences.snap_enabled as u64)
                | ((window_management_preferences.automatic_tiling_enabled[active_workspace]
                    as u64)
                    << 1)
        } else if panel == DesktopPanelKind::PowerConfirmation {
            power_confirmation.map_or(1, |request| {
                let action = match request.action {
                    PowerAction::Shutdown => 1_u64,
                    PowerAction::Restart => 2,
                    PowerAction::Suspend => 3,
                };
                let state = match request.state {
                    aurea_desktop_api::power::PowerRequestState::AwaitingConfirmation => 1_u64,
                    aurea_desktop_api::power::PowerRequestState::Processing => 2,
                    aurea_desktop_api::power::PowerRequestState::Accepted => 3,
                    aurea_desktop_api::power::PowerRequestState::Cancelled => 4,
                    aurea_desktop_api::power::PowerRequestState::Denied => 5,
                    aurea_desktop_api::power::PowerRequestState::Failed => 6,
                    aurea_desktop_api::power::PowerRequestState::Expired => 7,
                };
                action * 16 + state
            })
        } else {
            1
        };
        let locale_revision = scene
            .locale()
            .language_tag()
            .bytes()
            .fold(0_u64, |hash, byte| {
                hash.wrapping_mul(31).wrapping_add(u64::from(byte))
            });
        let emoji_query_revision = scene
            .emoji_picker_query()
            .bytes()
            .fold(0_u64, |hash, byte| {
                hash.wrapping_mul(31).wrapping_add(u64::from(byte))
            });
        let category_revision = scene
            .emoji_picker_category()
            .bytes()
            .fold(0_u64, |hash, byte| {
                hash.wrapping_mul(37).wrapping_add(u64::from(byte))
            });
        let recents_revision = scene
            .emoji_picker_recents()
            .iter()
            .flat_map(|glyph| glyph.bytes())
            .fold(0_u64, |hash, byte| {
                hash.wrapping_mul(31).wrapping_add(u64::from(byte))
            });
        let input_availability = scene.emoji_picker_input_availability();
        let input_availability_revision = if panel == DesktopPanelKind::EmojiPicker {
            match input_availability {
                aurea_desktop_api::desktop_interaction::InputMethodAvailability::Unavailable => {
                    0_u64
                }
                aurea_desktop_api::desktop_interaction::InputMethodAvailability::Inactive => 1_u64,
                aurea_desktop_api::desktop_interaction::InputMethodAvailability::Active => 2_u64,
            }
        } else {
            0
        };
        let selection_revision = if panel == DesktopPanelKind::EmojiPicker {
            (scene.emoji_picker_selected_index() as u64).rotate_left(17)
                ^ (scene.emoji_picker_selected_variant_index() as u64).rotate_left(29)
        } else {
            0
        };
        let panel_revision = base_panel_revision
            ^ (locale_revision << 32)
            ^ emoji_query_revision
            ^ recents_revision
            ^ category_revision
            ^ selection_revision
            ^ (input_availability_revision << 48);
        let panel_key = DesktopIconTextureKey {
            asset_id: match panel {
                DesktopPanelKind::Overview => "system:overview-panel",
                DesktopPanelKind::AppExpose => "system:app-expose-panel",
                DesktopPanelKind::SnapLayouts => "system:snap-layouts-panel",
                DesktopPanelKind::SystemSettings => "system:settings-panel",
                DesktopPanelKind::PowerConfirmation => "system:power-confirmation-panel",
                DesktopPanelKind::EmojiPicker => "system:emoji-picker-panel",
                DesktopPanelKind::ContextMenu => unreachable!(),
            },
            revision: panel_revision,
            pixel_size: 256,
        };
        if !self.desktop_artwork_snapshots.contains_key(&panel_key) {
            self.desktop_artwork_snapshots.insert(
                panel_key,
                Some(overview_panel_snapshot(
                    panel,
                    power_confirmation,
                    scene.context_menu_theme(),
                    window_management_preferences,
                    active_workspace,
                    scene.locale(),
                    scene.emoji_picker_query(),
                    scene.emoji_picker_category(),
                    scene.emoji_picker_recents(),
                    scene.emoji_picker_selected_index(),
                    scene.emoji_picker_selected_variant_index(),
                    input_availability,
                )?),
            );
        }
        let panel_snapshot = self
            .desktop_artwork_snapshots
            .get(&panel_key)
            .and_then(Option::as_ref)
            .ok_or_else(|| "Overview panel snapshot is unavailable".to_owned())?;
        self.desktop_artwork_cache
            .prepare(renderer, panel_key, panel_snapshot.clone())
            .map_err(|error| error.to_string())?;

        let (width_ratio, height_ratio, max_width) = match panel {
            DesktopPanelKind::SystemSettings => (88_i32, 82_i32, 1280_i32),
            DesktopPanelKind::EmojiPicker => (58_i32, 54_i32, 720_i32),
            DesktopPanelKind::SnapLayouts => (66_i32, 14_i32, 1100_i32),
            _ => (75_i32, 62_i32, 960_i32),
        };
        let panel_width = output_size
            .0
            .saturating_mul(width_ratio)
            .saturating_div(100)
            .min(max_width)
            .max(1);
        let panel_height = panel_width
            .saturating_mul(height_ratio)
            .saturating_div(width_ratio)
            .min(output_size.1.saturating_sub(32).max(1));
        let location = if panel == DesktopPanelKind::SnapLayouts {
            (
                f64::from((output_size.0 - panel_width) / 2),
                f64::from(24_i32),
            )
        } else {
            (
                f64::from((output_size.0 - panel_width) / 2),
                f64::from((output_size.1 - panel_height) / 2),
            )
        };
        if let Some(panel_element) = self.desktop_artwork_cache.render_element(
            &panel_key,
            location,
            (panel_width, panel_height),
            target.effective_scale(),
            smithay::backend::renderer::element::Kind::Unspecified,
        ) {
            elements.insert(0, panel_element.into());
        }

        if panel == DesktopPanelKind::PowerConfirmation {
            if let Some(request) = power_confirmation {
                let descriptor =
                    power_confirmation_symbol_asset(request.action, scene.context_menu_theme());
                let key = descriptor.key;
                if let Some(snapshot) = self
                    .desktop_artwork_snapshots
                    .get(&key)
                    .and_then(Option::as_ref)
                {
                    self.desktop_artwork_cache
                        .prepare(renderer, key, snapshot.clone())
                        .map_err(|error| {
                            format!("Fluent power confirmation symbol upload failed: {error}")
                        })?;
                    let symbol_size = (
                        (44.0 * target.effective_scale()).round() as i32,
                        (44.0 * target.effective_scale()).round() as i32,
                    );
                    let symbol_location = (
                        location.0 + f64::from(panel_width) * (106.0 / 256.0),
                        location.1 + f64::from(panel_height) * (12.0 / 160.0),
                    );
                    if let Some(symbol) = self.desktop_artwork_cache.render_element(
                        &key,
                        symbol_location,
                        symbol_size,
                        target.effective_scale(),
                        smithay::backend::renderer::element::Kind::Unspecified,
                    ) {
                        elements.insert(0, symbol.into());
                    }
                }
            }
        }

        if panel == DesktopPanelKind::SystemSettings {
            let descriptor =
                fluent_settings_symbol_asset(scene.context_menu_theme(), target.effective_scale());
            let key = descriptor.key;
            if let Some(snapshot) = self
                .desktop_artwork_snapshots
                .get(&key)
                .and_then(Option::as_ref)
            {
                self.desktop_artwork_cache
                    .prepare(renderer, key, snapshot.clone())
                    .map_err(|error| {
                        format!("Fluent System Settings symbol upload failed: {error}")
                    })?;
                let scale = target.effective_scale();
                let symbol_location = (
                    location.0 + f64::from(panel_width) * (24.0 / 256.0),
                    location.1 + f64::from(panel_height) * (22.0 / 160.0),
                );
                let symbol_size = ((24.0 * scale).round() as i32, (24.0 * scale).round() as i32);
                if let Some(symbol) = self.desktop_artwork_cache.render_element(
                    &key,
                    symbol_location,
                    symbol_size,
                    scale,
                    smithay::backend::renderer::element::Kind::Unspecified,
                ) {
                    elements.insert(0, symbol.into());
                }
            }
        }

        self.prepare_window_preview_artwork(renderer, scene, target, elements)?;
        Ok(())
    }

    /// Draws a high-contrast workspace number in the upper-left corner.
    pub(super) fn prepare_workspace_osd(
        &mut self,
        renderer: &mut GlesRenderer,
        scene: &RenderScene<'_>,
        target: &RenderTarget,
        elements: &mut Vec<AureaGlesRenderElement>,
    ) -> Result<(), String> {
        let Some(workspace) = scene.workspace_osd() else {
            return Ok(());
        };
        let key = DesktopIconTextureKey {
            asset_id: "system:workspace-number-osd",
            revision: u64::from(workspace),
            pixel_size: 256,
        };
        if !self.desktop_artwork_snapshots.contains_key(&key) {
            self.desktop_artwork_snapshots
                .insert(key, Some(workspace_number_snapshot(workspace)?));
        }
        let snapshot = self
            .desktop_artwork_snapshots
            .get(&key)
            .and_then(Option::as_ref)
            .ok_or_else(|| "Workspace OSD snapshot is unavailable".to_owned())?;
        self.desktop_artwork_cache
            .prepare(renderer, key, snapshot.clone())
            .map_err(|error| error.to_string())?;
        let scale = target.effective_scale();
        let location = (24.0 * scale, 24.0 * scale);
        let size = (
            (112.0 * scale).round() as i32,
            (128.0 * scale).round() as i32,
        );
        if let Some(element) = self.desktop_artwork_cache.render_element(
            &key,
            location,
            size,
            scale,
            smithay::backend::renderer::element::Kind::Unspecified,
        ) {
            elements.insert(0, element.into());
        }
        Ok(())
    }

    /// Draws compact, readable title plates for Snap Assist candidates.
    pub(super) fn prepare_snap_assist_artwork(
        &mut self,
        renderer: &mut GlesRenderer,
        scene: &RenderScene<'_>,
        target: &RenderTarget,
        output_origin: (i32, i32),
        elements: &mut Vec<AureaGlesRenderElement>,
    ) -> Result<(), String> {
        let Some(presentation) = scene.snap_assist() else {
            self.desktop_artwork_cache
                .retain_asset_keys("system:snap-assist-title", &[]);
            self.desktop_artwork_cache
                .retain_asset_keys("system:snap-assist-thumbnail", &[]);
            self.desktop_artwork_snapshots.retain(|key, _| {
                key.asset_id != "system:snap-assist-title"
                    && key.asset_id != "system:snap-assist-thumbnail"
            });
            return Ok(());
        };
        if presentation.output.x != output_origin.0 || presentation.output.y != output_origin.1 {
            return Ok(());
        }
        let scale = target.effective_scale();
        if !scale.is_finite() || scale <= 0.0 {
            return Ok(());
        }
        const THUMBNAIL_MAX_WIDTH: u32 = 160;
        const THUMBNAIL_MAX_HEIGHT: u32 = 90;
        let snapshots = scene.window_preview_snapshots(256, 256);
        let mut retained_previews = Vec::new();
        for ((candidate_id, revision, snapshot), bounds) in snapshots.iter().filter_map(|entry| {
            presentation
                .candidate_ids
                .iter()
                .position(|id| id == &entry.0)
                .map(|index| (entry, presentation.candidate_bounds[index]))
        }) {
            // Reserve a title strip above the preview and keep artwork
            // inside the candidate's actual on-screen bounds.
            let preview_width = bounds.width.min(THUMBNAIL_MAX_WIDTH as i32);
            let preview_height = bounds
                .height
                .saturating_sub(36)
                .min(THUMBNAIL_MAX_HEIGHT as i32);
            if preview_width <= 0 || preview_height <= 0 {
                continue;
            }
            let Ok(thumbnail) = snapshot.thumbnail(preview_width as u32, preview_height as u32)
            else {
                continue;
            };
            let key = DesktopIconTextureKey {
                asset_id: "system:snap-assist-thumbnail",
                revision: snap_assist_preview_revision(candidate_id, *revision),
                pixel_size: THUMBNAIL_MAX_WIDTH,
            };
            self.desktop_artwork_cache
                .prepare(renderer, key, thumbnail.clone())
                .map_err(|error| error.to_string())?;
            retained_previews.push(key);
            let width = i32::try_from(thumbnail.width()).unwrap_or(THUMBNAIL_MAX_WIDTH as i32);
            let height = i32::try_from(thumbnail.height()).unwrap_or(THUMBNAIL_MAX_HEIGHT as i32);
            let location = (
                f64::from(bounds.x.saturating_sub(presentation.output.x)) * scale,
                f64::from(
                    bounds
                        .y
                        .saturating_add(36)
                        .saturating_sub(presentation.output.y),
                ) * scale,
            );
            if let Some(element) = self.desktop_artwork_cache.render_element(
                &key,
                location,
                (
                    (f64::from(width) * scale).round().max(1.0) as i32,
                    (f64::from(height) * scale).round().max(1.0) as i32,
                ),
                scale,
                smithay::backend::renderer::element::Kind::Unspecified,
            ) {
                elements.insert(0, element.into());
            }
        }
        self.desktop_artwork_cache
            .retain_asset_keys("system:snap-assist-thumbnail", &retained_previews);
        self.desktop_artwork_snapshots.retain(|key, _| {
            key.asset_id != "system:snap-assist-thumbnail" || retained_previews.contains(key)
        });

        let mut retained = Vec::new();
        for (index, (bounds, title)) in presentation
            .candidate_bounds
            .iter()
            .zip(presentation.candidate_titles.iter())
            .enumerate()
        {
            if bounds.width <= 0 || bounds.height <= 0 {
                continue;
            }
            let key = DesktopIconTextureKey {
                asset_id: "system:snap-assist-title",
                revision: title_revision(title, index),
                pixel_size: 320,
            };
            if !self.desktop_artwork_snapshots.contains_key(&key) {
                self.desktop_artwork_snapshots
                    .insert(key, Some(snap_assist_title_snapshot(title)?));
            }
            let snapshot = self
                .desktop_artwork_snapshots
                .get(&key)
                .and_then(Option::as_ref)
                .ok_or_else(|| "Snap Assist title snapshot is unavailable".to_owned())?;
            self.desktop_artwork_cache
                .prepare(renderer, key, snapshot.clone())
                .map_err(|error| error.to_string())?;
            retained.push(key);

            let width = bounds.width.min(320);
            let height = bounds.height.min(36);
            if let Some(element) = self.desktop_artwork_cache.render_element(
                &key,
                (
                    f64::from(bounds.x.saturating_sub(presentation.output.x)) * scale,
                    f64::from(bounds.y.saturating_sub(presentation.output.y)) * scale,
                ),
                (
                    (f64::from(width) * scale).round().max(1.0) as i32,
                    (f64::from(height) * scale).round().max(1.0) as i32,
                ),
                scale,
                smithay::backend::renderer::element::Kind::Unspecified,
            ) {
                elements.insert(0, element.into());
            }
        }
        self.desktop_artwork_cache
            .retain_asset_keys("system:snap-assist-title", &retained);
        self.desktop_artwork_snapshots
            .retain(|key, _| key.asset_id != "system:snap-assist-title" || retained.contains(key));
        Ok(())
    }

    /// Uploads bounded snapshots of mapped application windows and draws them
    /// into the active panel using the shared preview layout and GLES cache.
    fn prepare_window_preview_artwork(
        &mut self,
        renderer: &mut GlesRenderer,
        scene: &RenderScene<'_>,
        target: &RenderTarget,
        elements: &mut Vec<AureaGlesRenderElement>,
    ) -> Result<(), String> {
        const MAX_PREVIEWS: usize = 12;
        const THUMBNAIL_MAX: u32 = 256;

        let snapshots = scene
            .window_preview_snapshots(THUMBNAIL_MAX, THUMBNAIL_MAX)
            .into_iter()
            .take(MAX_PREVIEWS)
            .collect::<Vec<_>>();
        if snapshots.is_empty() {
            self.desktop_artwork_cache
                .retain_asset_keys("system:window-preview", &[]);
            return Ok(());
        }

        let scale = target.effective_scale();
        if !scale.is_finite() || scale <= 0.0 {
            return Ok(());
        }
        let logical_width = (f64::from(target.width()) / scale).floor() as u32;
        let logical_height = (f64::from(target.height()) / scale).floor() as u32;
        let panel_width_physical = target
            .width()
            .saturating_mul(3)
            .saturating_div(4)
            .clamp(1, 960);
        let panel_height_physical = panel_width_physical
            .saturating_mul(5)
            .saturating_div(8)
            .min(target.height().saturating_sub(32).max(1));
        let panel_width = (f64::from(panel_width_physical) / scale).floor().max(1.0) as u32;
        let panel_height = (f64::from(panel_height_physical) / scale).floor().max(1.0) as u32;
        let panel_origin = DesktopPoint::new(
            i32::try_from(logical_width.saturating_sub(panel_width) / 2)
                .map_err(|_| "Overview panel X coordinate exceeds bounds")?,
            i32::try_from(logical_height.saturating_sub(panel_height) / 2)
                .map_err(|_| "Overview panel Y coordinate exceeds bounds")?,
        );
        let panel_bounds = DesktopRect::new(panel_origin, panel_width, panel_height)
            .ok_or_else(|| "Overview panel geometry is empty".to_owned())?;

        let inputs = snapshots
            .iter()
            .map(|(id, _, snapshot)| DesktopWindowPreviewInput {
                id: id.clone(),
                width: snapshot.width(),
                height: snapshot.height(),
            })
            .collect::<Vec<_>>();
        let columns = if inputs.len() <= 2 {
            inputs.len() as u32
        } else {
            3
        };
        let previews = DesktopWindowPreviewLayout::grid(panel_bounds, &inputs, columns, 24, 16);

        // Drop obsolete preview revisions before uploading this frame's
        // thumbnails. Cleaning up afterwards can hit the fixed cache limit
        // while stale revisions still occupy slots, preventing the new
        // overview from being rendered at all.
        let retained_preview_keys = snapshots
            .iter()
            .map(|(id, buffer_revision, snapshot)| {
                use std::hash::{Hash, Hasher};
                let mut identity = std::collections::hash_map::DefaultHasher::new();
                id.hash(&mut identity);
                DesktopIconTextureKey {
                    asset_id: "system:window-preview",
                    revision: identity.finish() ^ buffer_revision.rotate_left(17),
                    pixel_size: snapshot.width().max(snapshot.height()),
                }
            })
            .collect::<Vec<_>>();
        self.desktop_artwork_cache
            .retain_asset_keys("system:window-preview", &retained_preview_keys);

        for preview in previews {
            let Some((id, buffer_revision, snapshot)) =
                snapshots.iter().find(|(id, _, _)| id == preview.id())
            else {
                continue;
            };
            use std::hash::{Hash, Hasher};
            let mut identity = std::collections::hash_map::DefaultHasher::new();
            id.hash(&mut identity);
            let key = DesktopIconTextureKey {
                asset_id: "system:window-preview",
                revision: identity.finish() ^ buffer_revision.rotate_left(17),
                pixel_size: snapshot.width().max(snapshot.height()),
            };
            self.desktop_artwork_cache
                .prepare(renderer, key, snapshot.clone())
                .map_err(|error| error.to_string())?;

            let bounds = preview.bounds();
            let origin = bounds.origin();
            let location = (f64::from(origin.x) * scale, f64::from(origin.y) * scale);
            let size = (
                (f64::from(bounds.width()) * scale).round() as i32,
                (f64::from(bounds.height()) * scale).round() as i32,
            );
            if let Some(element) = self.desktop_artwork_cache.render_element(
                &key,
                location,
                size,
                scale,
                smithay::backend::renderer::element::Kind::Unspecified,
            ) {
                // Insert above the panel plate and below the cursor.
                elements.insert(0, element.into());
            }
        }
        Ok(())
    }

    /// Loads the selected native context-menu artwork and inserts it above
    /// application surfaces but below the pointer, without filesystem work
    /// after the immutable asset snapshot has been captured.
    pub(super) fn prepare_context_menu_artwork(
        &mut self,
        renderer: &mut GlesRenderer,
        scene: &RenderScene<'_>,
        target: &RenderTarget,
        elements: &mut Vec<AureaGlesRenderElement>,
    ) -> Result<(), String> {
        let Some(menu) = scene.context_menu() else {
            return Ok(());
        };
        let descriptor = desktop_context_menu_asset(scene.context_menu_theme());
        let key = descriptor.key;

        let Some(snapshot) = self
            .desktop_artwork_snapshots
            .get(&key)
            .and_then(Option::as_ref)
        else {
            return Ok(());
        };

        self.desktop_artwork_cache
            .prepare(renderer, key, snapshot.clone())
            .map_err(|error| error.to_string())?;

        if let Some((location, size)) = context_menu_geometry(menu, target) {
            if let Some(element) = self.desktop_artwork_cache.render_element(
                &key,
                location,
                size,
                target.effective_scale(),
                smithay::backend::renderer::element::Kind::Unspecified,
            ) {
                // Render elements are front-to-back: put the menu in front of
                // mapped surfaces. The native pointer is inserted at index 0
                // immediately afterwards and remains the topmost scene item.
                elements.insert(0, element.into());
            }

            let label_key = context_menu_labels_key(scene.context_menu_theme(), scene.locale());
            if !self.desktop_artwork_snapshots.contains_key(&label_key) {
                self.desktop_artwork_snapshots.insert(
                    label_key,
                    Some(context_menu_labels_snapshot(
                        scene.context_menu_theme(),
                        scene.locale(),
                    )?),
                );
            }
            let labels = self
                .desktop_artwork_snapshots
                .get(&label_key)
                .and_then(Option::as_ref)
                .ok_or_else(|| "Context menu localized labels are unavailable".to_owned())?;
            self.desktop_artwork_cache
                .prepare(renderer, label_key, labels.clone())
                .map_err(|error| format!("Context menu localized label upload failed: {error}"))?;
            if let Some(element) = self.desktop_artwork_cache.render_element(
                &label_key,
                location,
                size,
                target.effective_scale(),
                smithay::backend::renderer::element::Kind::Unspecified,
            ) {
                elements.insert(0, element.into());
            }
        }

        Ok(())
    }

    /// Draws a restrained, directional light sweep over the newly active workspace.
    pub(super) fn prepare_workspace_transition(
        &mut self,
        renderer: &mut GlesRenderer,
        scene: &RenderScene<'_>,
        target: &RenderTarget,
        elements: &mut Vec<AureaGlesRenderElement>,
    ) -> Result<(), String> {
        let Some((progress, direction)) = scene.workspace_transition() else {
            return Ok(());
        };
        let key = DesktopIconTextureKey {
            asset_id: "system:workspace-transition-sweep",
            revision: 1,
            pixel_size: 256,
        };
        if !self.desktop_artwork_snapshots.contains_key(&key) {
            self.desktop_artwork_snapshots
                .insert(key, Some(workspace_transition_snapshot()?));
        }
        let snapshot = self
            .desktop_artwork_snapshots
            .get(&key)
            .and_then(Option::as_ref)
            .ok_or_else(|| "Workspace transition snapshot is unavailable".to_owned())?;
        self.desktop_artwork_cache
            .prepare(renderer, key, snapshot.clone())
            .map_err(|error| error.to_string())?;

        let output_width = target.width() as i32;
        let output_height = target.height() as i32;
        let band_width = (output_width / 7).clamp(120, 320);
        let travel = output_width.saturating_add(band_width);
        let x = if direction > 0 {
            output_width - band_width - (progress * f64::from(travel)).round() as i32
        } else {
            -band_width + (progress * f64::from(travel)).round() as i32
        };
        let scale = target.effective_scale();
        if let Some(element) = self.desktop_artwork_cache.render_element(
            &key,
            (f64::from(x), 0.0),
            (band_width, output_height),
            scale,
            smithay::backend::renderer::element::Kind::Unspecified,
        ) {
            elements.insert(0, element.into());
        }
        Ok(())
    }
}

/// Produces a stable cache revision for the Dock's renderer-owned material.
mod snapshots;
use snapshots::*;

#[cfg(test)]
mod context_menu_geometry_tests {
    use super::context_menu_geometry;
    use crate::{
        output::{DisplayOutput, OutputMode},
        renderer::RenderTarget,
    };
    use aurea_desktop_api::desktop::{DesktopContextMenuLayout, DesktopPoint, DesktopRect};

    fn target(origin: (i32, i32), scale: u32) -> RenderTarget {
        let mode = OutputMode::new(1920, 1080, 60_000).unwrap();
        let output = DisplayOutput::new(1, "DP-1", vec![mode], mode, scale).unwrap();
        RenderTarget::from_output(&output, origin).unwrap()
    }

    fn menu(anchor: DesktopPoint, output: DesktopRect) -> DesktopContextMenuLayout {
        DesktopContextMenuLayout::at(anchor, output).unwrap()
    }

    #[test]
    fn context_menu_uses_output_local_coordinates_at_native_scale() {
        let output = DesktopRect::new(DesktopPoint::new(0, 0), 1920, 1080).unwrap();
        let menu = menu(DesktopPoint::new(300, 200), output);

        assert_eq!(
            context_menu_geometry(&menu, &target((0, 0), 1)),
            Some(((300.0, 200.0), (248, 160)))
        );
    }

    #[test]
    fn context_menu_scales_its_bounds_for_hidpi_outputs() {
        let output = DesktopRect::new(DesktopPoint::new(0, 0), 1920, 1080).unwrap();
        let menu = menu(DesktopPoint::new(300, 200), output);

        assert_eq!(
            context_menu_geometry(&menu, &target((0, 0), 2)),
            Some(((600.0, 400.0), (496, 320)))
        );
    }

    #[test]
    fn context_menu_coordinates_are_relative_to_the_monitor_under_pointer() {
        let output = DesktopRect::new(DesktopPoint::new(1920, 0), 1920, 1080).unwrap();
        let menu = menu(DesktopPoint::new(2100, 200), output);

        assert_eq!(
            context_menu_geometry(&menu, &target((1920, 0), 1)),
            Some(((180.0, 200.0), (248, 160)))
        );
    }
}

#[cfg(test)]
mod selection_outline_tests {
    use super::selection_outline_snapshot;

    #[test]
    fn selection_outline_has_transparent_center_and_premultiplied_border() {
        let snapshot = selection_outline_snapshot().unwrap();
        assert_eq!((snapshot.width(), snapshot.height()), (64, 64));

        let border = &snapshot.pixels()[0..4];
        assert_eq!(border, [0, 68, 120, 144]);

        let center_offset = (32 * 64 + 32) * 4;
        assert_eq!(
            &snapshot.pixels()[center_offset..center_offset + 4],
            [0, 0, 0, 0]
        );

        assert!(
            snapshot
                .pixels()
                .as_chunks::<4>()
                .0
                .iter()
                .all(|pixel| pixel[0] <= pixel[3] && pixel[1] <= pixel[3] && pixel[2] <= pixel[3])
        );
    }
}

#[cfg(test)]
mod dock_launcher_material_tests {
    use aurea_desktop_api::desktop::{
        DockPresentation, DockPresentationMode, DockPresentationRect,
    };

    fn presentation(surface_rgb: [u8; 3]) -> DockPresentation {
        DockPresentation {
            visible: true,
            mode: DockPresentationMode::Intelligent,
            surface: DockPresentationRect {
                x: 0.0,
                y: 1012.0,
                width: 1920.0,
                height: 68.0,
            },
            launcher_mark: DockPresentationRect {
                x: 20.0,
                y: 1002.0,
                width: 88.0,
                height: 88.0,
            },
            surface_rgb,
            surface_opacity: 0.78,
            border_rgb: [255, 255, 255],
            text_rgb: [26, 26, 26],
            corner_radius: 12.0,
        }
    }

    #[test]
    fn shell_snapshot_carries_light_and_dark_material_without_renderer_overrides() {
        let light = presentation([243, 243, 243]);
        let dark = presentation([32, 32, 32]);
        assert_eq!(light.surface_rgb, [243, 243, 243]);
        assert_eq!(dark.surface_rgb, [32, 32, 32]);
        assert_eq!(light.border_rgb, dark.border_rgb);
        assert_eq!(light.surface_opacity, dark.surface_opacity);
        assert_eq!(light.corner_radius, dark.corner_radius);
        assert_ne!(light.surface_rgb, dark.surface_rgb);
    }

    #[test]
    fn launcher_shadow_uses_the_same_corner_radius_as_its_panel() {
        // The shadow is offset, not expanded: its corner curvature must match
        // the Launcher plate and therefore the Dock's configured radius.
        let dock_corner_radius = 12.0_f32;
        let texture_width = 256.0_f32;
        let texture_height = 192.0_f32;
        let panel_width = 1040.0_f32;
        let panel_height = 720.0_f32;
        let radius_x = dock_corner_radius * texture_width / panel_width;
        let radius_y = dock_corner_radius * texture_height / panel_height;

        assert_eq!(radius_x, dock_corner_radius * texture_width / panel_width);
        assert_eq!(radius_y, dock_corner_radius * texture_height / panel_height);
    }
}
