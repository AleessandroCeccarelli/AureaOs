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
        // The first pinned application is Aurea Terminal. Use its original
        // theme-aware transparent artwork rather than a generic Fluent symbol.
        let terminal_icon =
            aurea_terminal_application_symbol_asset(scene.context_menu_theme(), scale);
        let terminal_rect = dock.terminal_icon_rect();
        let icon_size = f64::from(terminal_rect.width) * scale;
        let icon_x = f64::from(terminal_rect.x) * scale;
        let icon_y = (f64::from(terminal_rect.y) + offset_y) * scale;
        if let Some(snapshot) = self
            .desktop_artwork_snapshots
            .get(&terminal_icon.key)
            .and_then(Option::as_ref)
        {
            self.desktop_artwork_cache
                .prepare(renderer, terminal_icon.key, snapshot.clone())
                .map_err(|error| format!("Aurea Terminal Dock artwork upload failed: {error}"))?;
            if let Some(element) = self.desktop_artwork_cache.render_element_with_alpha(
                &terminal_icon.key,
                (icon_x, icon_y),
                (icon_size.round() as i32, icon_size.round() as i32),
                scale,
                motion_alpha,
                smithay::backend::renderer::element::Kind::Unspecified,
            ) {
                elements.insert(0, element.into());
            }
        }

        // The running-applications zone is independent from Quick Launch.
        // Reuse the same Terminal artwork at the larger running-app scale only
        // while a live compositor-owned Terminal window exists.
        let mut running_app_ids = Vec::<String>::new();
        for window in scene.dock_windows() {
            if !window.app_id.is_empty() && !running_app_ids.contains(&window.app_id) {
                running_app_ids.push(window.app_id.clone());
            }
        }
        if let Some(terminal_index) = running_app_ids
            .iter()
            .position(|app_id| app_id.to_ascii_lowercase().contains("terminal"))
            && let Some(running_rect) =
                dock.running_application_icon_rect(terminal_index, running_app_ids.len(), 0.0)
            && let Some(snapshot) = self
                .desktop_artwork_snapshots
                .get(&terminal_icon.key)
                .and_then(Option::as_ref)
        {
            self.desktop_artwork_cache
                .prepare(renderer, terminal_icon.key, snapshot.clone())
                .map_err(|error| format!("Aurea Terminal running icon upload failed: {error}"))?;
            let running_size = (f64::from(running_rect.width) * scale).round() as i32;
            if let Some(element) = self.desktop_artwork_cache.render_element_with_alpha(
                &terminal_icon.key,
                (
                    f64::from(running_rect.x) * scale,
                    (f64::from(running_rect.y) + offset_y) * scale,
                ),
                (running_size, running_size),
                scale,
                motion_alpha,
                smithay::backend::renderer::element::Kind::Unspecified,
            ) {
                elements.insert(0, element.into());
            }
        }

        // A restrained Fluent-blue marker belongs to the running icon,
        // never to its pinned Quick Launch counterpart.
        if let Some(terminal_index) = running_app_ids
            .iter()
            .position(|app_id| app_id.to_ascii_lowercase().contains("terminal"))
            && let Some(running_rect) =
                dock.running_application_icon_rect(terminal_index, running_app_ids.len(), 0.0)
        {
            let focused = scene.dock_windows().iter().any(|window| {
                window.focused && window.app_id.to_ascii_lowercase().contains("terminal")
            });
            let indicator_width = if focused { 24_u32 } else { 10_u32 };
            let indicator_key = DesktopIconTextureKey {
                asset_id: "system:dock-running-indicator",
                revision: if focused { 1 } else { 0 },
                pixel_size: 24,
            };
            if let std::collections::hash_map::Entry::Vacant(entry) =
                self.desktop_artwork_snapshots.entry(indicator_key)
            {
                let mut pixels = vec![0_u8; 24 * 4 * 4];
                for pixel in pixels.as_chunks_mut::<4>().0.iter_mut() {
                    pixel.copy_from_slice(&[0, 103, 192, 255]);
                }
                entry.insert(Some(
                    crate::render::shm_buffer::ShmBufferSnapshot::from_rgba8(24, 4, pixels)
                        .map_err(|error| {
                            format!("Dock running indicator snapshot is invalid: {error}")
                        })?,
                ));
            }
            if let Some(snapshot) = self
                .desktop_artwork_snapshots
                .get(&indicator_key)
                .and_then(Option::as_ref)
            {
                self.desktop_artwork_cache
                    .prepare(renderer, indicator_key, snapshot.clone())
                    .map_err(|error| format!("Dock running indicator upload failed: {error}"))?;
                let x = running_rect.x + (running_rect.width - indicator_width as f32) / 2.0;
                if let Some(element) = self.desktop_artwork_cache.render_element_with_alpha(
                    &indicator_key,
                    (
                        f64::from(x) * scale,
                        (f64::from(running_rect.y + running_rect.height + 2.0) + offset_y) * scale,
                    ),
                    (
                        (f64::from(indicator_width) * scale).round() as i32,
                        (4.0 * scale).round() as i32,
                    ),
                    scale,
                    motion_alpha,
                    smithay::backend::renderer::element::Kind::Unspecified,
                ) {
                    elements.insert(0, element.into());
                }
            }
        }

        // The fixed System Area is anchored to the right reservation, never
        // positioned from the running-app collection. Its glyphs are selected
        // exclusively from the Shell-published immutable service snapshot.
        let system_status = scene.dock_system_status();
        let audio_symbol = if system_status.audio.muted {
            SymbolName::AudioVolumeMute
        } else {
            SymbolName::AudioVolume
        };
        let network_symbol = match system_status.network {
            aurea_desktop_api::desktop::DockNetworkState::Wireless { .. } => {
                SymbolName::NetworkWireless
            }
            _ => SymbolName::NetworkCheck,
        };
        let bluetooth_symbol = match system_status.bluetooth.activity {
            aurea_desktop_api::desktop::DockBluetoothActivity::Discovering
            | aurea_desktop_api::desktop::DockBluetoothActivity::Pairing => {
                SymbolName::BluetoothSearching
            }
            aurea_desktop_api::desktop::DockBluetoothActivity::Idle => SymbolName::Bluetooth,
        };
        let system_icons = [
            (
                aurea_desktop_api::desktop::DockSystemControl::Volume,
                audio_symbol,
                1.0_f32,
            ),
            (
                aurea_desktop_api::desktop::DockSystemControl::Network,
                network_symbol,
                if matches!(
                    system_status.network,
                    aurea_desktop_api::desktop::DockNetworkState::Unavailable
                        | aurea_desktop_api::desktop::DockNetworkState::Disconnected
                        | aurea_desktop_api::desktop::DockNetworkState::WirelessDisabled
                        | aurea_desktop_api::desktop::DockNetworkState::WirelessDisconnected
                        | aurea_desktop_api::desktop::DockNetworkState::EthernetDisconnected
                ) {
                    0.58
                } else {
                    1.0
                },
            ),
            (
                aurea_desktop_api::desktop::DockSystemControl::Bluetooth,
                bluetooth_symbol,
                if system_status.bluetooth.available && system_status.bluetooth.enabled {
                    1.0
                } else {
                    0.58
                },
            ),
            (
                aurea_desktop_api::desktop::DockSystemControl::Clock,
                SymbolName::Clock,
                1.0,
            ),
        ];
        for (control, symbol, status_alpha) in system_icons {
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
                .cloned()
            else {
                continue;
            };
            self.desktop_artwork_cache
                .prepare(renderer, descriptor.key, snapshot)
                .map_err(|error| format!("Dock System Area symbol upload failed: {error}"))?;
            let icon_rect = dock.system_control_icon_rect(control);
            let icon_size = (f64::from(icon_rect.width) * scale).round() as i32;
            let icon_x = f64::from(icon_rect.x) * scale;
            let icon_y = (f64::from(icon_rect.y) + offset_y) * scale;
            if let Some(element) = self.desktop_artwork_cache.render_element_with_alpha(
                &descriptor.key,
                (icon_x, icon_y),
                (icon_size, icon_size),
                scale,
                motion_alpha * status_alpha,
                smithay::backend::renderer::element::Kind::Unspecified,
            ) {
                elements.insert(0, element.into());
            }
        }

        // Clipboard history is a badge on the existing Clock/System Area slot,
        // never a permanent application icon. Its count and visibility come
        // from the immutable Shell presentation snapshot.
        if let Some(badge_rect) = dock.clipboard_history_badge_rect() {
            let count = dock.clipboard_history_count.min(99);
            let badge_key = DesktopIconTextureKey {
                asset_id: "system:dock-clipboard-history-badge",
                revision: u64::from(count)
                    ^ match scheme {
                        ColorScheme::Light => 1_u64 << 48,
                        ColorScheme::Dark => 0,
                    },
                pixel_size: 64,
            };
            if let std::collections::hash_map::Entry::Vacant(entry) =
                self.desktop_artwork_snapshots.entry(badge_key)
            {
                let mut pixels = vec![0_u8; 64 * 28 * 4];
                let accent = aurea_human_interfaces::resolve_color(
                    aurea_desktop_api::appearance::SemanticColorRole::PrimaryAccent,
                    scheme,
                )
                .expect("Dock badge accent token must resolve");
                let foreground = aurea_human_interfaces::resolve_color(
                    aurea_desktop_api::appearance::SemanticColorRole::TextOnAccent,
                    scheme,
                )
                .expect("Dock badge foreground token must resolve");
                let fill = [accent.red, accent.green, accent.blue, 248];
                for y in 0..28_usize {
                    for x in 0..64_usize {
                        let nearest_x = x.clamp(12, 51);
                        let nearest_y = y.clamp(12, 15);
                        let dx = x as i32 - nearest_x as i32;
                        let dy = y as i32 - nearest_y as i32;
                        if dx * dx + dy * dy <= 144 {
                            let offset = (y * 64 + x) * 4;
                            pixels[offset..offset + 4].copy_from_slice(&fill);
                        }
                    }
                }
                crate::render::text::draw_ui_text(
                    &mut pixels,
                    64,
                    28,
                    &count.to_string(),
                    24,
                    19,
                    12.0,
                    [foreground.red, foreground.green, foreground.blue],
                )?;
                entry.insert(Some(
                    crate::render::shm_buffer::ShmBufferSnapshot::from_rgba8(64, 28, pixels)
                        .map_err(|error| {
                            format!("Dock clipboard badge snapshot is invalid: {error}")
                        })?,
                ));
            }
            if let Some(snapshot) = self
                .desktop_artwork_snapshots
                .get(&badge_key)
                .and_then(Option::as_ref)
            {
                self.desktop_artwork_cache
                    .prepare(renderer, badge_key, snapshot.clone())
                    .map_err(|error| format!("Dock clipboard badge upload failed: {error}"))?;
                if let Some(element) = self.desktop_artwork_cache.render_element_with_alpha(
                    &badge_key,
                    (
                        f64::from(badge_rect.x) * scale,
                        (f64::from(badge_rect.y) + offset_y) * scale,
                    ),
                    (
                        (f64::from(badge_rect.width) * scale).round() as i32,
                        (f64::from(badge_rect.height) * scale).round() as i32,
                    ),
                    scale,
                    motion_alpha,
                    smithay::backend::renderer::element::Kind::Unspecified,
                ) {
                    elements.insert(0, element.into());
                }
            }
        }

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
