// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Generic pinned and running application icon artwork.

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
        let icon = fluent_symbol_asset(
            SymbolName::Apps,
            SymbolVariant::Regular,
            scene.context_menu_theme(),
            scale,
        );
        let mut running_app_ids = Vec::<String>::new();
        for window in scene.dock_windows() {
            if !window.app_id.is_empty() && !running_app_ids.contains(&window.app_id) {
                running_app_ids.push(window.app_id.clone());
            }
        }

        // Quick Launch is an application-independent area. Until the Shell
        // publishes per-entry icon descriptors, use the shared application
        // glyph rather than embedding an application identity in the renderer.
        if let Some(rect) = dock.quick_launch_icon_rect(0, 1)
            && let Some(snapshot) = self
                .desktop_artwork_snapshots
                .get(&icon.key)
                .and_then(Option::as_ref)
        {
            self.desktop_artwork_cache
                .prepare(renderer, icon.key, snapshot.clone())
                .map_err(|error| format!("Dock favorite icon upload failed: {error}"))?;
            let size = (f64::from(rect.width) * scale).round() as i32;
            if let Some(element) = self.desktop_artwork_cache.render_element_with_alpha(
                &icon.key,
                (
                    f64::from(rect.x) * scale,
                    (f64::from(rect.y) + offset_y) * scale,
                ),
                (size, size),
                scale,
                motion_alpha,
                smithay::backend::renderer::element::Kind::Unspecified,
            ) {
                elements.insert(0, element.into());
            }
        }

        // Every running application receives the same generic rendering path.
        // App identity is used only for grouping and focus state, never to
        // select application-specific behavior or artwork.
        if let Some(snapshot) = self
            .desktop_artwork_snapshots
            .get(&icon.key)
            .and_then(Option::as_ref)
        {
            self.desktop_artwork_cache
                .prepare(renderer, icon.key, snapshot.clone())
                .map_err(|error| format!("Dock application icon upload failed: {error}"))?;
            for (index, app_id) in running_app_ids.iter().enumerate() {
                let Some(rect) =
                    dock.running_application_icon_rect(index, running_app_ids.len(), 0.0)
                else {
                    continue;
                };
                let size = (f64::from(rect.width) * scale).round() as i32;
                if let Some(element) = self.desktop_artwork_cache.render_element_with_alpha(
                    &icon.key,
                    (
                        f64::from(rect.x) * scale,
                        (f64::from(rect.y) + offset_y) * scale,
                    ),
                    (size, size),
                    scale,
                    motion_alpha,
                    smithay::backend::renderer::element::Kind::Unspecified,
                ) {
                    elements.insert(0, element.into());
                }

                let focused = scene.dock_windows().iter().any(|window| {
                    window.focused && window.app_id == *app_id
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
                    let x = rect.x + (rect.width - indicator_width as f32) / 2.0;
                    if let Some(element) = self.desktop_artwork_cache.render_element_with_alpha(
                        &indicator_key,
                        (
                            f64::from(x) * scale,
                            (f64::from(rect.y + rect.height + 2.0) + offset_y) * scale,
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
        }
        Ok(running_app_ids)
    }
}
