// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Focused desktop presentation operations for Smithay outputs.

use super::*;

impl SmithayDrmOutput {
    /// Renders the focused application's shared menu bar using bounded GLES textures.
    ///
    /// The bar background is a single 1x1 texture stretched across the output;
    /// each localized label is rasterized independently so no artwork texture
    /// exceeds the desktop cache's 256-pixel dimension limit.
    pub(in crate::drm::smithay_output) fn prepare_application_menu_artwork(
        &mut self,
        renderer: &mut GlesRenderer,
        scene: &RenderScene<'_>,
        target: &RenderTarget,
        elements: &mut Vec<AureaGlesRenderElement>,
    ) -> Result<(), String> {
        const ASSET: &str = "system:application-menu-bar";
        let Some(menu_bar) = scene.application_menu_bar() else {
            self.desktop_artwork_cache.retain_asset_keys(ASSET, &[]);
            self.desktop_artwork_snapshots
                .retain(|key, _| key.asset_id != ASSET);
            return Ok(());
        };
        if menu_bar.menus.is_empty() {
            self.desktop_artwork_cache.retain_asset_keys(ASSET, &[]);
            self.desktop_artwork_snapshots
                .retain(|key, _| key.asset_id != ASSET);
            return Ok(());
        }

        use std::hash::{Hash, Hasher};
        let scale = target.effective_scale();
        if !scale.is_finite() || scale <= 0.0 {
            return Ok(());
        }
        let output_width = i32::try_from(target.width())
            .map_err(|_| "Application menu output width is not representable")?;
        let bar_height = (40.0 * scale).round().clamp(1.0, 256.0) as i32;
        if output_width <= 0 || output_width > 8192 {
            return Err("Application menu output width is outside the supported range".to_owned());
        }

        let theme = scene.context_menu_theme();
        let (surface, foreground) = match theme {
            DesktopTheme::Light => ([243_u8, 243, 243, 250], [32_u8, 32, 32]),
            DesktopTheme::Dark => ([31_u8, 31, 31, 250], [245_u8, 245, 245]),
        };
        let theme_revision = match theme {
            DesktopTheme::Light => 0_u64,
            DesktopTheme::Dark => 1_u64,
        };
        let background_key = DesktopIconTextureKey {
            asset_id: ASSET,
            revision: theme_revision,
            pixel_size: 1,
        };
        if !self.desktop_artwork_snapshots.contains_key(&background_key) {
            self.desktop_artwork_snapshots.insert(
                background_key,
                Some(
                    crate::render::shm_buffer::ShmBufferSnapshot::from_rgba8(
                        1,
                        1,
                        surface.to_vec(),
                    )
                    .map_err(|error| format!("Application menu background is invalid: {error}"))?,
                ),
            );
        }
        let background = self
            .desktop_artwork_snapshots
            .get(&background_key)
            .and_then(Option::as_ref)
            .ok_or_else(|| "Application menu background snapshot is unavailable".to_owned())?;
        self.desktop_artwork_cache
            .prepare(renderer, background_key, background.clone())
            .map_err(|error| format!("Application menu background upload failed: {error}"))?;
        if let Some(element) = self.desktop_artwork_cache.render_element(
            &background_key,
            (0.0, 0.0),
            (output_width, bar_height),
            scale,
            smithay::backend::renderer::element::Kind::Unspecified,
        ) {
            elements.insert(0, element.into());
        }

        let mut retained = vec![background_key];
        let mut x = (14.0 * scale).round() as i32;
        let baseline = (26.0 * scale).round() as i32;
        let font_size = (14.0 * scale).clamp(10.0, 48.0) as f32;
        let horizontal_padding = (12.0 * scale).round() as i32;
        let gap = (4.0 * scale).round() as i32;
        for (index, menu) in menu_bar.menus.iter().enumerate() {
            let estimated_text_width = (menu.label.chars().count() as f32 * font_size * 0.62)
                .ceil()
                .max(1.0) as usize;
            let texture_width = estimated_text_width
                .saturating_add((horizontal_padding * 2) as usize)
                .clamp(1, 256);
            let element_width = texture_width as i32;
            if x.saturating_add(element_width) > output_width {
                break;
            }
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            menu.label.hash(&mut hasher);
            index.hash(&mut hasher);
            theme_revision.hash(&mut hasher);
            (scale.to_bits()).hash(&mut hasher);
            let key = DesktopIconTextureKey {
                asset_id: ASSET,
                revision: hasher.finish(),
                pixel_size: texture_width as u32,
            };
            if !self.desktop_artwork_snapshots.contains_key(&key) {
                let mut pixels = vec![0_u8; texture_width * bar_height as usize * 4];
                draw_ui_text(
                    &mut pixels,
                    texture_width,
                    bar_height as usize,
                    menu.label,
                    horizontal_padding,
                    baseline,
                    font_size,
                    foreground,
                )?;
                let snapshot = crate::render::shm_buffer::ShmBufferSnapshot::from_rgba8(
                    texture_width as u32,
                    bar_height as u32,
                    pixels,
                )
                .map_err(|error| format!("Application menu label snapshot is invalid: {error}"))?;
                self.desktop_artwork_snapshots.insert(key, Some(snapshot));
            }
            let snapshot = self
                .desktop_artwork_snapshots
                .get(&key)
                .and_then(Option::as_ref)
                .ok_or_else(|| "Application menu label snapshot is unavailable".to_owned())?;
            self.desktop_artwork_cache
                .prepare(renderer, key, snapshot.clone())
                .map_err(|error| format!("Application menu label upload failed: {error}"))?;
            if let Some(element) = self.desktop_artwork_cache.render_element(
                &key,
                (f64::from(x), 0.0),
                (texture_width as i32, bar_height),
                scale,
                smithay::backend::renderer::element::Kind::Unspecified,
            ) {
                elements.insert(0, element.into());
            }
            retained.push(key);
            x = x.saturating_add(element_width).saturating_add(gap);
        }

        self.desktop_artwork_cache
            .retain_asset_keys(ASSET, &retained);
        self.desktop_artwork_snapshots
            .retain(|key, _| key.asset_id != ASSET || retained.contains(key));
        Ok(())
    }

    pub(in crate::drm::smithay_output) fn prepare_workspace_osd(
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
        if let std::collections::hash_map::Entry::Vacant(entry) =
            self.desktop_artwork_snapshots.entry(key)
        {
            entry.insert(Some(workspace_number_snapshot(workspace)?));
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

    pub(in crate::drm::smithay_output) fn prepare_snap_bar_artwork(
        &mut self,
        renderer: &mut GlesRenderer,
        scene: &RenderScene<'_>,
        target: &RenderTarget,
        output_origin: (i32, i32),
        elements: &mut Vec<AureaGlesRenderElement>,
    ) -> Result<(), String> {
        let Some((bar, selected)) = scene.drag_preview().and_then(|preview| preview.snap_bar)
        else {
            self.desktop_artwork_cache
                .retain_asset_keys("system:snap-bar-label", &[]);
            self.desktop_artwork_snapshots
                .retain(|key, _| key.asset_id != "system:snap-bar-label");
            return Ok(());
        };
        if bar.output.x != output_origin.0 || bar.output.y != output_origin.1 {
            return Ok(());
        }
        let scale = target.effective_scale();
        if !scale.is_finite() || scale <= 0.0 {
            return Ok(());
        }

        let theme = scene.context_menu_theme();
        let theme_revision = match theme {
            DesktopTheme::Light => 1_u64 << 62,
            DesktopTheme::Dark => 0,
        };
        let mut retained = Vec::with_capacity(bar.cards.len());
        for (index, card) in bar.cards.iter().enumerate() {
            let label = card.label_text().resolve(scene.locale());
            let active = Some(card.preset) == selected;
            let key = DesktopIconTextureKey {
                asset_id: "system:snap-bar-label",
                revision: title_revision(label, index)
                    ^ theme_revision
                    ^ if active { 1_u64 << 63 } else { 0 },
                pixel_size: 320,
            };
            if let std::collections::hash_map::Entry::Vacant(entry) =
                self.desktop_artwork_snapshots.entry(key)
            {
                entry.insert(Some(snap_bar_label_snapshot(label, active, theme)?));
            }
            let snapshot = self
                .desktop_artwork_snapshots
                .get(&key)
                .and_then(Option::as_ref)
                .ok_or_else(|| "Snap Bar localized label snapshot is unavailable".to_owned())?;
            self.desktop_artwork_cache
                .prepare(renderer, key, snapshot.clone())
                .map_err(|error| format!("Snap Bar localized label upload failed: {error}"))?;
            retained.push(key);

            let width = card.rect.width.saturating_sub(16);
            let height = 22.min(card.rect.height.saturating_sub(8));
            if width <= 0 || height <= 0 {
                continue;
            }
            let location = (
                f64::from(card.rect.x.saturating_sub(output_origin.0) + 8) * scale,
                f64::from(
                    card.rect
                        .y
                        .saturating_add(card.rect.height)
                        .saturating_sub(height + 3)
                        .saturating_sub(output_origin.1),
                ) * scale,
            );
            let size = (
                (f64::from(width) * scale).round().max(1.0) as i32,
                (f64::from(height) * scale).round().max(1.0) as i32,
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
        }
        self.desktop_artwork_cache
            .retain_asset_keys("system:snap-bar-label", &retained);
        self.desktop_artwork_snapshots
            .retain(|key, _| key.asset_id != "system:snap-bar-label" || retained.contains(key));
        Ok(())
    }

    pub(in crate::drm::smithay_output) fn prepare_snap_assist_artwork(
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
                .retain_asset_keys("system:snap-assist-thumbnail-frame", &[]);
            self.desktop_artwork_cache
                .retain_asset_keys("system:snap-assist-guidance", &[]);
            self.desktop_artwork_cache
                .retain_asset_keys("system:snap-assist-focus-ring", &[]);
            self.desktop_artwork_cache
                .retain_asset_keys("system:snap-assist-thumbnail", &[]);
            self.desktop_artwork_snapshots.retain(|key, _| {
                key.asset_id != "system:snap-assist-title"
                    && key.asset_id != "system:snap-assist-thumbnail"
                    && key.asset_id != "system:snap-assist-thumbnail-frame"
                    && key.asset_id != "system:snap-assist-guidance"
                    && key.asset_id != "system:snap-assist-focus-ring"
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
        use crate::tiling::snap_assist::{
            CANDIDATE_THUMBNAIL_MAX_HEIGHT, CANDIDATE_THUMBNAIL_MAX_WIDTH, CANDIDATE_TITLE_HEIGHT,
            CANDIDATE_TITLE_MAX_WIDTH,
        };
        const THUMBNAIL_MAX_WIDTH: u32 = CANDIDATE_THUMBNAIL_MAX_WIDTH as u32;
        const THUMBNAIL_MAX_HEIGHT: u32 = CANDIDATE_THUMBNAIL_MAX_HEIGHT as u32;
        let snapshots = scene.window_preview_snapshots(256, 256);
        let mut retained_previews = Vec::new();
        let mut retained_frames = Vec::new();
        for ((candidate_id, revision, snapshot), bounds, selected) in
            snapshots.iter().filter_map(|entry| {
                presentation
                    .candidate_ids
                    .iter()
                    .position(|id| id == &entry.0)
                    .map(|index| {
                        (
                            entry,
                            presentation.candidate_bounds[index],
                            index == presentation.selected_candidate_index,
                        )
                    })
            })
        {
            // Reserve a title strip above the preview and keep artwork
            // inside the candidate's actual on-screen bounds.
            let preview_width = bounds.width.min(THUMBNAIL_MAX_WIDTH as i32);
            let preview_height = bounds
                .height
                .saturating_sub(CANDIDATE_TITLE_HEIGHT)
                .min(THUMBNAIL_MAX_HEIGHT as i32);
            if preview_width <= 0 || preview_height <= 0 {
                continue;
            }
            let Ok(thumbnail) = snapshot.thumbnail(preview_width as u32, preview_height as u32)
            else {
                continue;
            };
            let theme = scene.context_menu_theme();
            let preview_revision = snap_assist_preview_revision(candidate_id, *revision);
            let width = i32::try_from(thumbnail.width()).unwrap_or(THUMBNAIL_MAX_WIDTH as i32);
            let height = i32::try_from(thumbnail.height()).unwrap_or(THUMBNAIL_MAX_HEIGHT as i32);
            let frame_width = width.saturating_add(16);
            let frame_height = height.saturating_add(16);
            let theme_revision = match theme {
                DesktopTheme::Light => 1_u64 << 61,
                DesktopTheme::Dark => 0,
            };
            let frame_key = DesktopIconTextureKey {
                asset_id: "system:snap-assist-thumbnail-frame",
                revision: preview_revision
                    ^ theme_revision
                    ^ if selected { 1_u64 << 63 } else { 0 }
                    ^ (u64::from(width as u32) << 32)
                    ^ u64::from(height as u32),
                pixel_size: THUMBNAIL_MAX_WIDTH,
            };
            if let std::collections::hash_map::Entry::Vacant(entry) =
                self.desktop_artwork_snapshots.entry(frame_key)
            {
                entry.insert(Some(snap_assist_thumbnail_frame_snapshot(
                    frame_width as u32,
                    frame_height as u32,
                    theme,
                    selected,
                )?));
            }
            let frame = self
                .desktop_artwork_snapshots
                .get(&frame_key)
                .and_then(Option::as_ref)
                .ok_or_else(|| "Snap Assist thumbnail frame is unavailable".to_owned())?;
            self.desktop_artwork_cache
                .prepare(renderer, frame_key, frame.clone())
                .map_err(|error| error.to_string())?;
            retained_frames.push(frame_key);

            let key = DesktopIconTextureKey {
                asset_id: "system:snap-assist-thumbnail",
                revision: preview_revision,
                pixel_size: THUMBNAIL_MAX_WIDTH,
            };
            self.desktop_artwork_cache
                .prepare(renderer, key, thumbnail.clone())
                .map_err(|error| error.to_string())?;
            retained_previews.push(key);
            let location = (
                f64::from(
                    bounds
                        .x
                        .saturating_add(8)
                        .saturating_sub(presentation.output.x),
                ) * scale,
                f64::from(
                    bounds
                        .y
                        .saturating_add(CANDIDATE_TITLE_HEIGHT)
                        .saturating_add(8)
                        .saturating_sub(presentation.output.y),
                ) * scale,
            );
            if let Some(element) = self.desktop_artwork_cache.render_element(
                &frame_key,
                (location.0 - 8.0 * scale, location.1 - 8.0 * scale),
                (
                    (f64::from(frame_width) * scale).round().max(1.0) as i32,
                    (f64::from(frame_height) * scale).round().max(1.0) as i32,
                ),
                scale,
                smithay::backend::renderer::element::Kind::Unspecified,
            ) {
                elements.insert(0, element.into());
            }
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
        self.desktop_artwork_cache
            .retain_asset_keys("system:snap-assist-thumbnail-frame", &retained_frames);
        self.desktop_artwork_snapshots.retain(|key, _| {
            key.asset_id != "system:snap-assist-thumbnail-frame" || retained_frames.contains(key)
        });

        // During keyboard/pointer focus changes, draw a transparent accent
        // ring at the interpolated card bounds. The thumbnails and title plates
        // stay fixed, so only the focus treatment moves between candidates.
        if let Some(animated_bounds) = presentation.animated_focus_bounds {
            let theme = scene.context_menu_theme();
            let ring_width = presentation
                .candidate_bounds
                .get(presentation.selected_candidate_index)
                .map_or(animated_bounds.width, |bounds| bounds.width)
                .max(16) as u32;
            let ring_height = presentation
                .candidate_bounds
                .get(presentation.selected_candidate_index)
                .map_or(animated_bounds.height, |bounds| bounds.height)
                .max(16) as u32;
            let theme_revision = match theme {
                DesktopTheme::Light => 1_u64 << 60,
                DesktopTheme::Dark => 0,
            };
            let ring_key = DesktopIconTextureKey {
                asset_id: "system:snap-assist-focus-ring",
                revision: theme_revision ^ (u64::from(ring_width) << 32) ^ u64::from(ring_height),
                pixel_size: ring_width.max(ring_height),
            };
            if let std::collections::hash_map::Entry::Vacant(entry) =
                self.desktop_artwork_snapshots.entry(ring_key)
            {
                entry.insert(Some(snap_assist_focus_ring_snapshot(
                    ring_width,
                    ring_height,
                    theme,
                )?));
            }
            let ring = self
                .desktop_artwork_snapshots
                .get(&ring_key)
                .and_then(Option::as_ref)
                .ok_or_else(|| "Snap Assist focus ring is unavailable".to_owned())?;
            self.desktop_artwork_cache
                .prepare(renderer, ring_key, ring.clone())
                .map_err(|error| error.to_string())?;
            if let Some(element) = self.desktop_artwork_cache.render_element(
                &ring_key,
                (
                    f64::from(animated_bounds.x.saturating_sub(presentation.output.x)) * scale,
                    f64::from(animated_bounds.y.saturating_sub(presentation.output.y)) * scale,
                ),
                (
                    (f64::from(ring_width) * scale).round().max(1.0) as i32,
                    (f64::from(ring_height) * scale).round().max(1.0) as i32,
                ),
                scale,
                smithay::backend::renderer::element::Kind::Unspecified,
            ) {
                elements.insert(0, element.into());
            }
            self.desktop_artwork_cache
                .retain_asset_keys("system:snap-assist-focus-ring", &[ring_key]);
        } else {
            self.desktop_artwork_cache
                .retain_asset_keys("system:snap-assist-focus-ring", &[]);
            self.desktop_artwork_snapshots
                .retain(|key, _| key.asset_id != "system:snap-assist-focus-ring");
        }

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
            let selected = index == presentation.selected_candidate_index;
            let theme = scene.context_menu_theme();
            let theme_revision = match theme {
                DesktopTheme::Light => 1_u64 << 62,
                DesktopTheme::Dark => 0,
            };
            let key = DesktopIconTextureKey {
                asset_id: "system:snap-assist-title",
                revision: title_revision(title, index)
                    ^ theme_revision
                    ^ if selected { 1_u64 << 63 } else { 0 },
                pixel_size: 320,
            };
            if let std::collections::hash_map::Entry::Vacant(entry) =
                self.desktop_artwork_snapshots.entry(key)
            {
                entry.insert(Some(snap_assist_title_snapshot(title, selected, theme)?));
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

            let width = bounds.width.min(CANDIDATE_TITLE_MAX_WIDTH);
            let height = bounds.height.min(CANDIDATE_TITLE_HEIGHT);
            if let Some(element) = self.desktop_artwork_cache.render_element(
                &key,
                (
                    f64::from(
                        bounds
                            .x
                            .saturating_add(8)
                            .saturating_sub(presentation.output.x),
                    ) * scale,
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

        // Keep one clear, localized instruction surface above the chooser so
        // users understand the purpose of the remaining-window suggestions.
        let guidance_key = DesktopIconTextureKey {
            asset_id: "system:snap-assist-guidance",
            revision: title_revision(scene.locale().language_tag(), 0)
                ^ match scene.context_menu_theme() {
                    DesktopTheme::Light => 1_u64 << 62,
                    DesktopTheme::Dark => 0,
                },
            pixel_size: 520,
        };
        if let std::collections::hash_map::Entry::Vacant(entry) =
            self.desktop_artwork_snapshots.entry(guidance_key)
        {
            entry.insert(Some(snap_assist_guidance_snapshot(
                scene.context_menu_theme(),
                scene.locale(),
            )?));
        }
        let guidance = self
            .desktop_artwork_snapshots
            .get(&guidance_key)
            .and_then(Option::as_ref)
            .ok_or_else(|| "Snap Assist guidance artwork is unavailable".to_owned())?;
        self.desktop_artwork_cache
            .prepare(renderer, guidance_key, guidance.clone())
            .map_err(|error| error.to_string())?;
        let guidance_width = 520.0_f64;
        let guidance_location = (
            (f64::from(presentation.output.width) - guidance_width).max(0.0) * 0.5 * scale,
            20.0 * scale,
        );
        if let Some(element) = self.desktop_artwork_cache.render_element(
            &guidance_key,
            guidance_location,
            (
                (guidance_width * scale).round().max(1.0) as i32,
                (72.0 * scale).round().max(1.0) as i32,
            ),
            scale,
            smithay::backend::renderer::element::Kind::Unspecified,
        ) {
            elements.insert(0, element.into());
        }
        self.desktop_artwork_cache
            .retain_asset_keys("system:snap-assist-guidance", &[guidance_key]);
        self.desktop_artwork_snapshots
            .retain(|key, _| key.asset_id != "system:snap-assist-guidance" || *key == guidance_key);
        Ok(())
    }

    pub(in crate::drm::smithay_output) fn prepare_window_preview_artwork(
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
            self.desktop_artwork_cache
                .retain_asset_keys("system:snap-group-badge", &[]);
            self.desktop_artwork_snapshots
                .retain(|key, _| key.asset_id != "system:snap-group-badge");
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

        let mut retained_group_badges = Vec::new();
        let theme = scene.context_menu_theme();
        let theme_revision = match theme {
            DesktopTheme::Light => 1_u64 << 59,
            DesktopTheme::Dark => 0,
        };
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

            if let Some(member_count) = scene.snap_group_member_count(id) {
                let badge_key = DesktopIconTextureKey {
                    asset_id: "system:snap-group-badge",
                    revision: (member_count as u64) ^ theme_revision,
                    pixel_size: 64,
                };
                if let std::collections::hash_map::Entry::Vacant(entry) =
                    self.desktop_artwork_snapshots.entry(badge_key)
                {
                    entry.insert(Some(snap_group_badge_snapshot(member_count, theme)?));
                }
                let badge = self
                    .desktop_artwork_snapshots
                    .get(&badge_key)
                    .and_then(Option::as_ref)
                    .ok_or_else(|| "Snap group badge artwork is unavailable".to_owned())?;
                self.desktop_artwork_cache
                    .prepare(renderer, badge_key, badge.clone())
                    .map_err(|error| format!("Snap group badge upload failed: {error}"))?;
                retained_group_badges.push(badge_key);
                let badge_location = (
                    (f64::from(origin.x + bounds.width() as i32 - 72) * scale),
                    (f64::from(origin.y + 8) * scale),
                );
                if let Some(element) = self.desktop_artwork_cache.render_element(
                    &badge_key,
                    badge_location,
                    (
                        (64.0 * scale).round().max(1.0) as i32,
                        (28.0 * scale).round().max(1.0) as i32,
                    ),
                    scale,
                    smithay::backend::renderer::element::Kind::Unspecified,
                ) {
                    elements.insert(0, element.into());
                }
            }
        }
        self.desktop_artwork_cache
            .retain_asset_keys("system:snap-group-badge", &retained_group_badges);
        self.desktop_artwork_snapshots.retain(|key, _| {
            key.asset_id != "system:snap-group-badge" || retained_group_badges.contains(key)
        });
        Ok(())
    }

    pub(in crate::drm::smithay_output) fn prepare_context_menu_artwork(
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

            // Every menu row resolves its text through the shared Human
            // Interfaces catalog. Primary actions remain icon-led; secondary
            // rows pair the Fluent glyph with the canonical localized label.
            let label_key =
                context_menu_labels_key(menu, scene.context_menu_theme(), scene.locale());
            if let std::collections::hash_map::Entry::Vacant(entry) =
                self.desktop_artwork_snapshots.entry(label_key)
            {
                entry.insert(Some(context_menu_labels_snapshot(
                    menu,
                    scene.context_menu_theme(),
                    scene.locale(),
                )?));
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
            // Only the active menu's text snapshot is needed. Context-specific
            // command sequences otherwise create unbounded cache revisions.
            self.desktop_artwork_cache
                .retain_asset_keys("system:context-menu-localized-labels", &[label_key]);
            self.desktop_artwork_snapshots.retain(|cached, _| {
                cached.asset_id != "system:context-menu-localized-labels" || *cached == label_key
            });

            // Semantic Fluent symbols are independent textures. This keeps
            // labels locale-specific while the same command glyph is reused
            // consistently across desktop and application menus.
            let scale = target.effective_scale();
            let menu_origin = menu.placement().bounds().origin();
            for item in menu.items() {
                let presentation =
                    aurea_human_interfaces::MenuCommandPresentation::new(item.command());
                let descriptor = crate::desktop::fluent_symbol_asset(
                    presentation.symbol,
                    presentation.symbol_variant,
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
                    .map_err(|error| {
                        format!("Context menu Fluent symbol upload failed: {error}")
                    })?;

                let item_bounds = item.bounds();
                let row_origin = item_bounds.origin();
                let icon_size = (20.0 * scale).round() as i32;
                let icon_x = match item.region() {
                    aurea_desktop_api::desktop::DesktopContextMenuRegion::Primary => {
                        let cell_center = f64::from(row_origin.x - menu_origin.x)
                            + f64::from(item_bounds.width()) / 2.0;
                        (cell_center * scale) - f64::from(icon_size) / 2.0
                    }
                    _ => f64::from(row_origin.x - menu_origin.x + 12) * scale,
                };
                let icon_y = (f64::from(row_origin.y - menu_origin.y)
                    + f64::from(item_bounds.height()) / 2.0)
                    * scale
                    - f64::from(icon_size) / 2.0;
                if let Some(element) = self.desktop_artwork_cache.render_element(
                    &descriptor.key,
                    (location.0 + icon_x, location.1 + icon_y),
                    (icon_size, icon_size),
                    scale,
                    smithay::backend::renderer::element::Kind::Unspecified,
                ) {
                    elements.insert(0, element.into());
                }
            }
        }

        Ok(())
    }

    pub(in crate::drm::smithay_output) fn prepare_workspace_transition(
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
        if let std::collections::hash_map::Entry::Vacant(entry) =
            self.desktop_artwork_snapshots.entry(key)
        {
            entry.insert(Some(workspace_transition_snapshot()?));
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
