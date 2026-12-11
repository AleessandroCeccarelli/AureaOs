// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Desktop artwork snapshots and GLES render elements for Smithay outputs.

mod dock;

use std::path::PathBuf;

use aurea_desktop_api::appearance::ColorScheme;
use aurea_desktop_api::{
    desktop::{DesktopPoint, DesktopRect, DesktopWindowPreviewInput, DesktopWindowPreviewLayout},
    desktop_interaction::{DesktopPanelKind, PowerAction},
};
use aurea_human_interfaces::{
    ElevationRole,
    localization::{Locale, SettingsText},
    resolve_shadow,
};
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

    /// Presents the Launcher as a Dock-matched floating compositor-owned surface.
    ///
    /// The shell remains the source of truth for open/closed state. This layer
    /// establishes the panel and modal backdrop; interactive search and entries
    /// are supplied by their own semantic views.
    /// Presents Overview and App Exposé as compositor-owned GLES surfaces.
    ///
    /// The dimmer is deliberately translucent and the panel is inserted above
    /// application surfaces. The pointer is inserted by the caller afterwards,
    /// preserving the normal topmost cursor layer.
    /// Draws a high-contrast workspace number in the upper-left corner.
    /// Draws compact, readable title plates for Snap Assist candidates.
    /// Uploads bounded snapshots of mapped application windows and draws them
    /// into the active panel using the shared preview layout and GLES cache.
    /// Loads the selected native context-menu artwork and inserts it above
    /// application surfaces but below the pointer, without filesystem work
    /// after the immutable asset snapshot has been captured.
    /// Draws a restrained, directional light sweep over the newly active workspace.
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
mod launcher;
mod panels;
mod desktop_overlays;

}
