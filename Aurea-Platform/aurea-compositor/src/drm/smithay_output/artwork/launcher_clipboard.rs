// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Launcher clipboard-history toggle and flyout presentation.

use aurea_desktop_api::desktop::DockPresentationRect;
use aurea_desktop_api::desktop_interaction::clipboard_history_layout as layout;
use aurea_human_interfaces::{SymbolName, SymbolVariant};
use smithay::backend::renderer::element::Kind;

use super::*;

fn hash_text(seed: u64, text: &str) -> u64 {
    text.bytes().fold(seed, |hash, byte| {
        hash.wrapping_mul(1_099_511_628_211) ^ u64::from(byte)
    })
}

pub(in crate::drm::smithay_output) struct LauncherClipboardArtworkContext<'a, 'scene> {
    pub(super) renderer: &'a mut GlesRenderer,
    pub(super) scene: &'a RenderScene<'scene>,
    pub(super) launcher_panel: DockPresentationRect,
    pub(super) output_size: (f32, f32),
    pub(super) scale: f64,
    pub(super) opacity: f32,
    pub(super) elements: &'a mut Vec<AureaGlesRenderElement>,
}

struct FlyoutElementContext<'a> {
    renderer: &'a mut GlesRenderer,
    theme: DesktopTheme,
    scale: f64,
    opacity: f32,
    elements: &'a mut Vec<AureaGlesRenderElement>,
}

impl SmithayDrmOutput {
    /// Draws the Fluent toggle inside the Launcher panel and, while open, the
    /// flyout on its right. Everything derives from `launcher_panel` (the
    /// animated panel rectangle) so it moves with the Launcher transition.
    pub(in crate::drm::smithay_output) fn prepare_launcher_clipboard_artwork(
        &mut self,
        context: LauncherClipboardArtworkContext<'_, '_>,
    ) -> Result<(), String> {
        let LauncherClipboardArtworkContext {
            renderer,
            scene,
            launcher_panel,
            output_size,
            scale,
            opacity,
            elements,
        } = context;
        let theme = scene.context_menu_theme();
        let open = scene.clipboard_flyout();

        // Toggle tile + Fluent clipboard glyph at the panel's top-right.
        let toggle = layout::toggle_rect(launcher_panel);
        {
            let mut element_context = FlyoutElementContext {
                renderer: &mut *renderer,
                theme,
                scale,
                opacity,
                elements: &mut *elements,
            };
            self.push_flyout_tile(&mut element_context, open.is_some(), toggle)?;
            self.push_flyout_symbol(&mut element_context, SymbolName::Clipboard, toggle)?;
        }
        let (Some(snapshot), Some(flyout)) =
            (open, layout::flyout_rect(launcher_panel, output_size))
        else {
            return Ok(());
        };

        // Same Acrylic recipe, radius and shadow as the Launcher panel.
        let (surface, border) = floating_panel_material(theme, scene.reduced_transparency());
        let raster = snapshots::FLYOUT_RASTER_SCALE as f32;
        let (tex_w, tex_h) = (
            (flyout.width * raster) as u32,
            (flyout.height * raster) as u32,
        );
        let radius =
            aurea_human_interfaces::resolve_radius(aurea_human_interfaces::RadiusRole::Panel)
                .expect("canonical floating-panel radius token must resolve")
                * raster;
        let panel_key = DesktopIconTextureKey {
            asset_id: "system:aurea-clipboard-flyout-panel",
            revision: dock_surface_revision(
                [surface[0], surface[1], surface[2]],
                [border[0], border[1], border[2]],
                f32::from(surface[3]) / 255.0,
                radius,
                radius,
                tex_w,
                tex_h,
            ),
            pixel_size: tex_w,
        };
        if let std::collections::hash_map::Entry::Vacant(entry) =
            self.desktop_artwork_snapshots.entry(panel_key)
        {
            entry.insert(Some(dock_surface_snapshot(
                tex_w,
                tex_h,
                [surface[0], surface[1], surface[2]],
                [border[0], border[1], border[2]],
                f32::from(surface[3]) / 255.0,
                radius,
                radius,
            )?));
        }
        let shadow_key = DesktopIconTextureKey {
            asset_id: "system:aurea-clipboard-flyout-shadow",
            revision: panel_key.revision ^ 0x434c_4950_424f_4152,
            pixel_size: tex_w.max(tex_h) + 96,
        };
        if let std::collections::hash_map::Entry::Vacant(entry) =
            self.desktop_artwork_snapshots.entry(shadow_key)
        {
            entry.insert(Some(floating_panel_shadow_snapshot(
                tex_w, tex_h, radius, radius, theme,
            )?));
        }
        for key in [shadow_key, panel_key] {
            let snap = self
                .desktop_artwork_snapshots
                .get(&key)
                .and_then(Option::as_ref)
                .cloned()
                .ok_or_else(|| "Clipboard flyout snapshot is unavailable".to_owned())?;
            self.desktop_artwork_cache
                .prepare(renderer, key, snap)
                .map_err(|error| format!("Clipboard flyout upload failed: {error}"))?;
        }
        let location = (f64::from(flyout.x) * scale, f64::from(flyout.y) * scale);
        let size = (
            (f64::from(flyout.width) * scale).round() as i32,
            (f64::from(flyout.height) * scale).round() as i32,
        );
        let padding = (48.0 * scale).round();
        if let Some(element) = self.desktop_artwork_cache.render_element_with_alpha(
            &shadow_key,
            (location.0 - padding, location.1 - padding),
            (
                size.0 + (2.0 * padding) as i32,
                size.1 + (2.0 * padding) as i32,
            ),
            scale,
            opacity,
            Kind::Unspecified,
        ) {
            elements.insert(0, element.into());
        }
        if let Some(element) = self.desktop_artwork_cache.render_element_with_alpha(
            &panel_key,
            location,
            size,
            scale,
            opacity,
            Kind::Unspecified,
        ) {
            elements.insert(0, element.into());
        }

        // Entries, header and call to action.
        let mut content_hash = hash_text(0xcbf2_9ce4_8422_2325, scene.locale().language_tag());
        content_hash = content_hash.wrapping_add(u64::from(snapshot.enabled));
        content_hash = content_hash.wrapping_add(match theme {
            DesktopTheme::Light => 1,
            DesktopTheme::Dark => 2,
        });
        content_hash = content_hash.wrapping_mul(31).wrapping_add(u64::from(tex_h));
        content_hash = content_hash
            .wrapping_mul(31)
            .wrapping_add(match snapshot.highlight {
                None => 0,
                Some(aurea_desktop_api::desktop_interaction::ClipboardPanelHighlight::Clear) => 1,
                Some(aurea_desktop_api::desktop_interaction::ClipboardPanelHighlight::Enable) => 2,
                Some(aurea_desktop_api::desktop_interaction::ClipboardPanelHighlight::Row(row)) => {
                    3 + row as u64
                }
            });
        for entry in &snapshot.entries {
            content_hash = hash_text(content_hash ^ entry.id.value(), &entry.preview);
        }
        let content_key = DesktopIconTextureKey {
            asset_id: "system:aurea-clipboard-flyout-content",
            revision: content_hash,
            pixel_size: tex_w,
        };
        if let std::collections::hash_map::Entry::Vacant(entry) =
            self.desktop_artwork_snapshots.entry(content_key)
        {
            entry.insert(Some(clipboard_flyout_content_snapshot(
                theme,
                scene.locale(),
                (flyout.width, flyout.height),
                snapshot,
            )?));
        }
        let content = self
            .desktop_artwork_snapshots
            .get(&content_key)
            .and_then(Option::as_ref)
            .cloned()
            .ok_or_else(|| "Clipboard flyout content is unavailable".to_owned())?;
        self.desktop_artwork_cache
            .prepare(renderer, content_key, content)
            .map_err(|error| format!("Clipboard flyout content upload failed: {error}"))?;
        if let Some(element) = self.desktop_artwork_cache.render_element_with_alpha(
            &content_key,
            location,
            size,
            scale,
            opacity,
            Kind::Unspecified,
        ) {
            elements.insert(0, element.into());
        }

        // The clear-history button: Fluent delete glyph, only while history is on.
        if snapshot.enabled {
            let clear = layout::clear_rect(flyout);
            let mut element_context = FlyoutElementContext {
                renderer: &mut *renderer,
                theme,
                scale,
                opacity,
                elements: &mut *elements,
            };
            self.push_flyout_symbol(&mut element_context, SymbolName::EditDelete, clear)?;
        }
        Ok(())
    }

    fn push_flyout_tile(
        &mut self,
        context: &mut FlyoutElementContext<'_>,
        active: bool,
        rect: DockPresentationRect,
    ) -> Result<(), String> {
        let renderer = &mut *context.renderer;
        let theme = context.theme;
        let scale = context.scale;
        let opacity = context.opacity;
        let elements = &mut *context.elements;
        let key = DesktopIconTextureKey {
            asset_id: "system:aurea-clipboard-tile",
            revision: u64::from(active)
                | (match theme {
                    DesktopTheme::Light => 2,
                    DesktopTheme::Dark => 4,
                }),
            pixel_size: 72,
        };
        if let std::collections::hash_map::Entry::Vacant(entry) =
            self.desktop_artwork_snapshots.entry(key)
        {
            entry.insert(Some(clipboard_button_tile_snapshot(theme, active)?));
        }
        let snap = self
            .desktop_artwork_snapshots
            .get(&key)
            .and_then(Option::as_ref)
            .cloned()
            .ok_or_else(|| "Clipboard tile snapshot is unavailable".to_owned())?;
        self.desktop_artwork_cache
            .prepare(renderer, key, snap)
            .map_err(|error| format!("Clipboard tile upload failed: {error}"))?;
        if let Some(element) = self.desktop_artwork_cache.render_element_with_alpha(
            &key,
            (f64::from(rect.x) * scale, f64::from(rect.y) * scale),
            (
                (f64::from(rect.width) * scale).round() as i32,
                (f64::from(rect.height) * scale).round() as i32,
            ),
            scale,
            opacity,
            Kind::Unspecified,
        ) {
            elements.insert(0, element.into());
        }
        Ok(())
    }

    /// Draws a preloaded Fluent glyph centered in `rect` at 60% of its side.
    fn push_flyout_symbol(
        &mut self,
        context: &mut FlyoutElementContext<'_>,
        symbol: SymbolName,
        rect: DockPresentationRect,
    ) -> Result<(), String> {
        let renderer = &mut *context.renderer;
        let theme = context.theme;
        let scale = context.scale;
        let opacity = context.opacity;
        let elements = &mut *context.elements;
        let descriptor = fluent_symbol_asset(symbol, SymbolVariant::Regular, theme, scale);
        let Some(snapshot) = self
            .desktop_artwork_snapshots
            .get(&descriptor.key)
            .and_then(Option::as_ref)
            .cloned()
        else {
            return Ok(());
        };
        self.desktop_artwork_cache
            .prepare(renderer, descriptor.key, snapshot)
            .map_err(|error| format!("Clipboard flyout symbol upload failed: {error}"))?;
        let side = rect.width * 0.6;
        let origin = (
            f64::from(rect.x + (rect.width - side) / 2.0) * scale,
            f64::from(rect.y + (rect.height - side) / 2.0) * scale,
        );
        let px = (f64::from(side) * scale).round() as i32;
        if let Some(element) = self.desktop_artwork_cache.render_element_with_alpha(
            &descriptor.key,
            origin,
            (px, px),
            scale,
            opacity,
            Kind::Unspecified,
        ) {
            elements.insert(0, element.into());
        }
        Ok(())
    }
}
