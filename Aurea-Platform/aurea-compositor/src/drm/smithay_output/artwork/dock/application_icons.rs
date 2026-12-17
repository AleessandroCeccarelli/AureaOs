// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Dock pinned and running application icon artwork.

use super::*;
use aurea_human_interfaces::{SymbolName, SymbolVariant};

impl SmithayDrmOutput {
    pub(super) fn prepare_dock_application_icons(
        &mut self,
        renderer: &mut GlesRenderer,
        scene: &RenderScene<'_>,
        elements: &mut Vec<AureaGlesRenderElement>,
        dock: aurea_desktop_api::desktop::DockPresentation,
        scale: f64,
        offset_y: f64,
        motion_alpha: f32,
    ) -> Result<Vec<String>, String> {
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
        Ok(running_app_ids)
    }
}
