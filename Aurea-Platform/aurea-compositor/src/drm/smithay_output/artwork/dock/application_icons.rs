// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Dock application identity projection and approved first-party icon rendering.
//!
//! Missing application artwork is deliberately omitted. The Dock never invents
//! a generic glyph or performs filesystem access from the frame loop.

use super::*;

impl SmithayDrmOutput {
    pub(super) fn prepare_dock_application_icons(
        &mut self,
        renderer: &mut GlesRenderer,
        scene: &RenderScene<'_>,
        elements: &mut Vec<AureaGlesRenderElement>,
        dock: aurea_desktop_api::desktop::DockPresentation,
        motion: DockArtworkMotion,
    ) -> Result<Vec<String>, String> {
        let DockArtworkMotion {
            scale,
            offset_y,
            alpha: motion_alpha,
        } = motion;
        let mut running_app_ids = Vec::<String>::new();
        for window in scene.dock_windows() {
            if !window.app_id.is_empty() && !running_app_ids.contains(&window.app_id) {
                running_app_ids.push(window.app_id.clone());
            }
        }

        let favorites = scene.dock_favorites();
        let favorite_count = favorites.len();
        for (index, desktop_entry_id) in favorites.entries.iter().enumerate() {
            let Some(desktop_entry_id) = desktop_entry_id.as_deref() else {
                continue;
            };

            let Some(icon_rect) = dock.quick_launch_icon_rect(index, favorite_count) else {
                continue;
            };
            let Some(aaib_id) = aaib_id_for_desktop_entry(desktop_entry_id) else {
                continue;
            };
            let Some(descriptor) =
                application_icon_asset(&aaib_id, scene.context_menu_theme(), scale)
            else {
                continue;
            };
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
                .map_err(|error| format!("Dock application icon upload failed: {error}"))?;

            let icon_size = (f64::from(icon_rect.width) * scale).round() as i32;
            let icon_x = f64::from(icon_rect.x) * scale;
            let icon_y = (f64::from(icon_rect.y) + offset_y) * scale;
            if let Some(element) = self.desktop_artwork_cache.render_element_with_alpha(
                &descriptor.key,
                (icon_x, icon_y),
                (icon_size, icon_size),
                scale,
                motion_alpha,
                smithay::backend::renderer::element::Kind::Unspecified,
            ) {
                elements.insert(0, element.into());
            }
        }

        // Running applications use the same canonical AAIB artwork as pinned
        // favorites, but occupy the independent center zone. Resolve the app ID
        // once per frame and keep the running marker separate from the icon.
        for (index, app_id) in running_app_ids.iter().enumerate() {
            let Some(icon_rect) = dock.running_application_icon_rect(
                index,
                running_app_ids.len(),
                scene.dock_running_apps_scroll_offset(),
            ) else {
                continue;
            };
            let Some(aaib_id) = aaib_id_for_application_id(app_id) else {
                continue;
            };
            let Some(descriptor) =
                application_icon_asset(&aaib_id, scene.context_menu_theme(), scale)
            else {
                continue;
            };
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
                .map_err(|error| format!("Dock running application icon upload failed: {error}"))?;

            let icon_size = (f64::from(icon_rect.width) * scale).round() as i32;
            let icon_x = f64::from(icon_rect.x) * scale;
            let icon_y = (f64::from(icon_rect.y) + offset_y) * scale;
            if let Some(element) = self.desktop_artwork_cache.render_element_with_alpha(
                &descriptor.key,
                (icon_x, icon_y),
                (icon_size, icon_size),
                scale,
                motion_alpha,
                smithay::backend::renderer::element::Kind::Unspecified,
            ) {
                elements.insert(0, element.into());
            }

            // A minimal underline communicates running state without adding
            // a permanent tile. The focused application receives the wider
            // accent mark; idle running applications use a quiet neutral mark.
            let focused = scene
                .dock_windows()
                .iter()
                .any(|window| window.app_id == *app_id && window.focused);
            let indicator_width = if focused { 14_u32 } else { 5_u32 };
            let indicator_height = 3_u32;
            let theme_revision = match scene.context_menu_theme() {
                DesktopTheme::Light => 0x4c49_4748_5400_0001_u64,
                DesktopTheme::Dark => 0x4441_524b_0000_0001_u64,
            };
            let indicator_revision = app_id.bytes().fold(
                theme_revision
                    ^ if focused {
                        0x464f_4355_5345_4401_u64
                    } else {
                        0x5255_4e4e_494e_4701_u64
                    },
                |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3),
            );
            let indicator_key = DesktopIconTextureKey {
                asset_id: "system:dock-running-indicator",
                revision: indicator_revision,
                pixel_size: indicator_width.max(indicator_height),
            };
            if let std::collections::hash_map::Entry::Vacant(entry) =
                self.desktop_artwork_snapshots.entry(indicator_key)
            {
                let accent = match scene.context_menu_theme() {
                    DesktopTheme::Light => [0, 120, 212],
                    DesktopTheme::Dark => [96, 205, 255],
                };
                let color = if focused {
                    accent
                } else {
                    match scene.context_menu_theme() {
                        DesktopTheme::Light => [128, 128, 128],
                        DesktopTheme::Dark => [160, 160, 160],
                    }
                };
                let mut pixels = vec![0_u8; (indicator_width * indicator_height * 4) as usize];
                for pixel in pixels.as_chunks_mut::<4>().0.iter_mut() {
                    pixel[..3].copy_from_slice(&color);
                    pixel[3] = 230;
                }
                let snapshot = crate::render::shm_buffer::ShmBufferSnapshot::from_rgba8(
                    indicator_width,
                    indicator_height,
                    pixels,
                )
                .map_err(|error| format!("Dock running indicator snapshot is invalid: {error}"))?;
                entry.insert(Some(snapshot));
            }
            if let Some(snapshot) = self
                .desktop_artwork_snapshots
                .get(&indicator_key)
                .and_then(Option::as_ref)
                .cloned()
            {
                self.desktop_artwork_cache
                    .prepare(renderer, indicator_key, snapshot)
                    .map_err(|error| format!("Dock running indicator upload failed: {error}"))?;
                let indicator_x =
                    icon_x + (f64::from(icon_size) - f64::from(indicator_width) * scale) / 2.0;
                let indicator_y = icon_y + f64::from(icon_size) + 2.0 * scale;
                if let Some(element) = self.desktop_artwork_cache.render_element_with_alpha(
                    &indicator_key,
                    (indicator_x, indicator_y),
                    (
                        (f64::from(indicator_width) * scale).round() as i32,
                        (f64::from(indicator_height) * scale).round() as i32,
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

/// Maps a running Wayland application ID to its AAIB bundle ID.
fn aaib_id_for_application_id(application_id: &str) -> Option<String> {
    let aaib_id = if application_id == "aurea-terminal" {
        "org.aureaos.Terminal"
    } else {
        application_id
    };
    if aaib_id.is_empty()
        || aaib_id.len() > 255
        || !aaib_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_'))
    {
        return None;
    }
    Some(aaib_id.to_owned())
}

/// Maps the installed Freedesktop desktop-entry identity to its AAIB bundle ID.
/// The historical built-in Terminal desktop ID remains a supported alias.
fn aaib_id_for_desktop_entry(desktop_entry_id: &str) -> Option<String> {
    let id = desktop_entry_id.strip_suffix(".desktop")?;
    let aaib_id = if id == "aurea-terminal" {
        "org.aureaos.Terminal"
    } else {
        id
    };
    if aaib_id.is_empty()
        || aaib_id.len() > 255
        || !aaib_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-' | b'_'))
    {
        return None;
    }
    Some(aaib_id.to_owned())
}
