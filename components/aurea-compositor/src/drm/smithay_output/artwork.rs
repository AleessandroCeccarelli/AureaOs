// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Desktop artwork snapshots and GLES render elements for Smithay outputs.

use std::path::PathBuf;

use smithay::backend::renderer::gles::GlesRenderer;

use crate::{
    desktop::{
        DesktopIconTextureKey, desktop_context_menu_asset, desktop_icon_asset,
        desktop_item_geometries, load_desktop_icon_snapshot,
    },
    render::{RenderScene, shm_buffer::ShmBufferSnapshot},
    renderer::RenderTarget,
};

use super::{AureaGlesRenderElement, SmithayDrmOutput};

impl SmithayDrmOutput {
    /// Loads and uploads the visible desktop artwork outside the filesystem hot path.
    pub(super) fn prepare_desktop_artwork(
        &mut self,
        renderer: &mut GlesRenderer,
        scene: &RenderScene<'_>,
        target: &RenderTarget,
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

            if !self.desktop_artwork_snapshots.contains_key(&key) {
                let root = std::env::var_os("AUREA_HUMAN_INTERFACES_ROOT")
                    .map(PathBuf::from)
                    .unwrap_or_else(|| PathBuf::from("/usr/share/aureaos/human-interfaces"));
                let snapshot = match load_desktop_icon_snapshot(&root, &descriptor) {
                    Ok((_, snapshot)) => Some(snapshot),
                    Err(error) => {
                        eprintln!("AureaOS: desktop artwork unavailable: {error}");
                        None
                    }
                };
                self.desktop_artwork_snapshots.insert(key, snapshot);
            }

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

            let location = (geometry.geometry.x() as f64, geometry.geometry.y() as f64);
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

        if !self.desktop_artwork_snapshots.contains_key(&key) {
            let root = std::env::var_os("AUREA_HUMAN_INTERFACES_ROOT")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("/usr/share/aureaos/human-interfaces"));
            let snapshot = match load_desktop_icon_snapshot(&root, &descriptor) {
                Ok((_, snapshot)) => Some(snapshot),
                Err(error) => {
                    eprintln!("AureaOS: context-menu artwork unavailable: {error}");
                    None
                }
            };
            self.desktop_artwork_snapshots.insert(key, snapshot);
        }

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
        }

        Ok(())
    }
}

/// Creates a small premultiplied-alpha blue outline for selected desktop items.
fn selection_outline_snapshot() -> Result<ShmBufferSnapshot, String> {
    const SIZE: usize = 64;
    const BORDER: usize = 3;
    const ALPHA: u8 = 144;
    // Premultiplied RGBA: every color component is bounded by alpha.
    const COLOR: [u8; 4] = [36, 84, 144, ALPHA];

    let mut pixels = vec![0_u8; SIZE * SIZE * 4];
    for y in 0..SIZE {
        for x in 0..SIZE {
            if x < BORDER || y < BORDER || x >= SIZE - BORDER || y >= SIZE - BORDER {
                let offset = (y * SIZE + x) * 4;
                pixels[offset..offset + 4].copy_from_slice(&COLOR);
            }
        }
    }

    ShmBufferSnapshot::from_rgba8(SIZE as u32, SIZE as u32, pixels)
        .map_err(|error| format!("AureaOS desktop selection artwork is invalid: {error}"))
}

/// Converts the shared global-logical context-menu bounds to one output's
/// transformed physical coordinates. Geometry is output-local and clipped
/// by the KMS target rather than assuming a single-monitor desktop origin.
fn context_menu_geometry(
    menu: &aurea_desktop_api::desktop::DesktopContextMenuLayout,
    target: &RenderTarget,
) -> Option<((f64, f64), (i32, i32))> {
    use smithay::utils::Transform;

    let bounds = menu.placement().bounds();
    let origin = bounds.origin();
    let logical_origin = (origin.x, origin.y);
    let logical_size = (bounds.width(), bounds.height());

    let geometry = if let Some(scale) = target.fractional_scale() {
        crate::render::geometry::surface_geometry_with_fractional_scale(
            logical_origin,
            logical_size,
            1,
            Transform::Normal,
            target.logical_origin(),
            scale,
        )?
    } else {
        crate::render::geometry::surface_geometry(
            logical_origin,
            logical_size,
            1,
            Transform::Normal,
            target.logical_origin(),
            target.scale(),
        )?
    };

    let geometry = crate::render::geometry::transform_geometry_for_output(
        geometry,
        target.width(),
        target.height(),
        target.transform(),
    )?;

    Some((
        (geometry.x() as f64, geometry.y() as f64),
        (
            i32::try_from(geometry.width()).ok()?,
            i32::try_from(geometry.height()).ok()?,
        ),
    ))
}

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
        assert_eq!(border, [36, 84, 144, 144]);

        let center_offset = (32 * 64 + 32) * 4;
        assert_eq!(
            &snapshot.pixels()[center_offset..center_offset + 4],
            [0, 0, 0, 0]
        );

        assert!(
            snapshot
                .pixels()
                .chunks_exact(4)
                .all(|pixel| pixel[0] <= pixel[3] && pixel[1] <= pixel[3] && pixel[2] <= pixel[3])
        );
    }
}
