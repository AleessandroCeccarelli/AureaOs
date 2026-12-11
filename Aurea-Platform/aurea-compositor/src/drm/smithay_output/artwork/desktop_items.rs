// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Desktop item artwork preparation and selection overlays.

use super::*;

impl SmithayDrmOutput {
    pub(in crate::drm::smithay_output) fn prepare_desktop_artwork(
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
                if let std::collections::hash_map::Entry::Vacant(entry) =
                    self.desktop_artwork_snapshots.entry(selection_key)
                {
                    entry.insert(Some(selection_outline_snapshot()?));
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
}
