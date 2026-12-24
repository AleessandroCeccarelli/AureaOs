// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! System notification toasts (top-right stack) and the volume/brightness OSD.
//!
//! Geometry comes from the shared `desktop_interaction` layout modules, the
//! same ones pointer input uses, so what is drawn is what is clickable.

use std::collections::hash_map::Entry;

use aurea_desktop_api::desktop::DockPresentationRect;
use aurea_desktop_api::desktop_interaction::notification_toast_layout::stack_layout;
use aurea_desktop_api::desktop_interaction::notification_toast_motion::{
    appear_opacity, slide_offset, stack_shift,
};
use aurea_desktop_api::desktop_interaction::osd::layout as osd_layout;
use aurea_desktop_api::desktop_interaction::{OsdKind, ToastHover};
use aurea_human_interfaces::{RadiusRole, SymbolName, SymbolVariant};
use smithay::backend::renderer::element::Kind;

use super::*;

/// Keyboard-identification dialog raster density (matches its builder).
const KEYBOARD_RASTER: f32 = 2.0;

fn mix(seed: u64, value: u64) -> u64 {
    seed.wrapping_mul(1_099_511_628_211) ^ value
}

fn hash_text(seed: u64, text: &str) -> u64 {
    text.bytes()
        .fold(seed, |hash, byte| mix(hash, u64::from(byte)))
}

/// Per-call drawing context shared by the helpers below.
pub(super) struct Pass<'a> {
    pub(super) renderer: &'a mut GlesRenderer,
    pub(super) theme: DesktopTheme,
    pub(super) scale: f64,
    pub(super) elements: &'a mut Vec<AureaGlesRenderElement>,
}

impl SmithayDrmOutput {
    /// Draws the toast stack and the OSD above everything except the cursor.
    pub(in crate::drm::smithay_output) fn prepare_notification_artwork(
        &mut self,
        renderer: &mut GlesRenderer,
        scene: &RenderScene<'_>,
        scale: f64,
        output_size: (f32, f32),
        elements: &mut Vec<AureaGlesRenderElement>,
    ) -> Result<(), String> {
        let mut pass = Pass {
            renderer,
            theme: scene.context_menu_theme(),
            scale,
            elements,
        };
        self.prepare_keyboard_identification(&mut pass, scene, output_size)?;
        self.prepare_notification_center(&mut pass, scene, output_size)?;
        self.prepare_toasts(&mut pass, scene, output_size)?;
        self.prepare_osd(&mut pass, scene, output_size)
    }

    fn prepare_keyboard_identification(
        &mut self,
        pass: &mut Pass<'_>,
        scene: &RenderScene<'_>,
        output_size: (f32, f32),
    ) -> Result<(), String> {
        let Some(presentation) = scene.keyboard_identification() else {
            return Ok(());
        };
        let Some(layout) =
            aurea_desktop_api::input::keyboard::KeyboardIdentificationDialogLayout::for_output(
                output_size.0,
                output_size.1,
            )
        else {
            return Ok(());
        };
        let rect = DockPresentationRect {
            x: layout.dialog.x,
            y: layout.dialog.y,
            width: layout.dialog.width,
            height: layout.dialog.height,
        };
        let theme = pass.theme;
        let (fill, border) =
            snapshots::floating_panel_material(theme, scene.reduced_transparency());
        self.push_panel(pass, rect, fill, border)?;

        let mut revision = hash_text(0x4b45_5942_4f41_5244, scene.locale().language_tag());
        revision = hash_text(revision, &presentation.device_name);
        revision = mix(revision, u64::from(layout.compact));
        revision = mix(revision, theme as u64);
        revision = mix(revision, u64::from(scene.reduced_transparency()));
        let content_key = DesktopIconTextureKey {
            asset_id: "system:aurea-keyboard-identification",
            revision,
            pixel_size: (rect.width * KEYBOARD_RASTER) as u32,
        };
        if let Entry::Vacant(slot) = self.desktop_artwork_snapshots.entry(content_key) {
            slot.insert(Some(snapshots::keyboard_identification_snapshot(
                theme,
                scene.locale(),
                presentation,
                layout,
            )?));
        }
        self.push_cached(pass, content_key, rect, 1.0)?;

        let to_output = |region: aurea_desktop_api::input::keyboard::KeyboardIdentificationRect| {
            DockPresentationRect {
                x: region.x,
                y: region.y,
                width: region.width,
                height: region.height,
            }
        };
        // Fluent symbol first, immediately followed by the textual content.
        self.push_symbol(
            pass,
            SymbolName::InputKeyboard,
            to_output(layout.symbol),
            0.82,
            theme,
            1.0,
        )?;
        self.push_symbol(
            pass,
            SymbolName::WindowClose,
            to_output(layout.close_action),
            0.52,
            theme,
            1.0,
        )?;
        Ok(())
    }

    fn prepare_toasts(
        &mut self,
        pass: &mut Pass<'_>,
        scene: &RenderScene<'_>,
        output_size: (f32, f32),
    ) -> Result<(), String> {
        let toasts = scene.notification_toasts();
        if toasts.entries.is_empty() {
            return Ok(());
        }
        let theme = pass.theme;
        let raster_scale = aurea_panel_raster::output_raster_scale(pass.scale);
        let raster = raster_scale as f32;
        let counts: Vec<usize> = toasts.entries.iter().map(|e| e.actions.len()).collect();
        let layout = stack_layout(output_size, &counts);
        let (fill, border) =
            snapshots::resolve_notification_material(theme, scene.reduced_transparency());

        // Entrance motion: slide in from the right and fade; cards below glide
        // down instead of jumping. "Reduce motion" shows toasts settled.
        let reduced = scene.reduced_motion();
        let appear: Vec<f32> = (0..layout.cards.len())
            .map(|index| {
                if reduced {
                    1.0
                } else {
                    toasts.appear.get(index).copied().unwrap_or(1.0)
                }
            })
            .collect();
        let slots: Vec<f32> = layout
            .cards
            .windows(2)
            .map(|pair| pair[1].card.y - pair[0].card.y)
            .collect();
        let moved = |rect: DockPresentationRect, index: usize| DockPresentationRect {
            x: rect.x + slide_offset(appear[index]),
            y: rect.y + stack_shift(index, &slots, &appear),
            ..rect
        };

        for (index, card) in layout.cards.iter().enumerate() {
            let entry = &toasts.entries[index];
            let opacity = appear_opacity(appear[index]);
            let (card_rect, close_rect) = (moved(card.card, index), moved(card.close, index));
            self.push_panel_with_opacity(pass, card_rect, fill, border, opacity)?;
            let mut hash = hash_text(0xcbf2_9ce4_8422_2325, scene.locale().language_tag());
            hash = hash_text(hash, &entry.title);
            hash = hash_text(hash, entry.body.as_deref().unwrap_or(""));
            hash = hash_text(hash, entry.app_name.as_deref().unwrap_or(""));
            hash = mix(hash, entry.urgency as u64);
            hash = mix(hash, theme as u64);
            hash = mix(hash, raster_scale as u64);
            for action in &entry.actions {
                hash = hash_text(hash, action.label());
            }
            hash = mix(
                hash,
                match toasts.hover {
                    Some(ToastHover::Close(i)) if i == index => 1,
                    Some(ToastHover::Action(i, j)) if i == index => 2 + j as u64,
                    _ => 0,
                },
            );
            let content_key = DesktopIconTextureKey {
                asset_id: "system:aurea-toast-content",
                revision: hash,
                pixel_size: (card.card.width * raster) as u32 + index as u32,
            };
            if let Entry::Vacant(slot) = self.desktop_artwork_snapshots.entry(content_key) {
                slot.insert(Some(snapshots::toast_card_content_snapshot(
                    theme,
                    scene.locale(),
                    raster_scale,
                    card,
                    entry,
                    index,
                    toasts.hover,
                )?));
            }
            self.push_cached(pass, content_key, card_rect, opacity)?;
            self.push_symbol(
                pass,
                SymbolName::WindowClose,
                close_rect,
                0.6,
                theme,
                opacity,
            )?;
        }

        if let Some(clear) = layout.clear_all {
            let hovered = toasts.hover == Some(ToastHover::ClearAll);
            let key = DesktopIconTextureKey {
                asset_id: "system:aurea-toast-clear-all",
                revision: hash_text(
                    mix(
                        mix(mix(0x434c_4541_5241_4c4c, theme as u64), u64::from(hovered)),
                        raster_scale as u64,
                    ),
                    scene.locale().language_tag(),
                ) ^ u64::from(scene.reduced_transparency()),
                pixel_size: (clear.width * raster) as u32,
            };
            if let Entry::Vacant(slot) = self.desktop_artwork_snapshots.entry(key) {
                slot.insert(Some(snapshots::toast_clear_all_snapshot(
                    theme,
                    scene.locale(),
                    raster_scale,
                    hovered,
                )?));
            }
            self.push_cached(pass, key, clear, 1.0)?;
        }
        Ok(())
    }

    fn prepare_osd(
        &mut self,
        pass: &mut Pass<'_>,
        scene: &RenderScene<'_>,
        output_size: (f32, f32),
    ) -> Result<(), String> {
        let Some(osd) = scene.system_osd() else {
            return Ok(());
        };
        let Some(plate) = osd_layout::plate_rect(output_size) else {
            return Ok(());
        };
        let opacity = osd.opacity.clamp(0.0, 1.0);
        let raster_scale = aurea_panel_raster::output_raster_scale(pass.scale);
        let level = if osd.event.kind == OsdKind::Volume && osd.event.muted {
            0
        } else {
            osd.event.level_percent
        };
        let key = DesktopIconTextureKey {
            asset_id: "system:aurea-osd-plate",
            revision: mix(
                mix(mix(0x4f53_4400, u64::from(level)), osd.event.kind as u64),
                raster_scale as u64,
            ),
            pixel_size: (plate.width * raster_scale as f32) as u32,
        };
        if let Entry::Vacant(slot) = self.desktop_artwork_snapshots.entry(key) {
            slot.insert(Some(snapshots::osd_plate_snapshot(
                pass.theme,
                raster_scale,
                osd,
            )?));
        }
        // The plate is dark in both themes, so its glyph uses the Dark variant
        // (white) regardless of the desktop theme.
        self.push_cached(pass, key, plate, opacity)?;
        let symbol = match osd.event.kind {
            OsdKind::Volume if osd.event.muted || level == 0 => SymbolName::AudioVolumeMute,
            OsdKind::Volume => SymbolName::AudioVolume,
            OsdKind::DisplayBrightness => SymbolName::DisplayBrightness,
            OsdKind::KeyboardBrightness => SymbolName::InputKeyboard,
        };
        self.push_symbol(
            pass,
            symbol,
            osd_layout::icon_rect(plate),
            1.0,
            DesktopTheme::Dark,
            opacity,
        )
    }

    /// Acrylic-style panel with soft shadow, as the Launcher flyouts do.
    pub(super) fn push_panel(
        &mut self,
        pass: &mut Pass<'_>,
        rect: DockPresentationRect,
        fill: [u8; 4],
        border: [u8; 4],
    ) -> Result<(), String> {
        self.push_panel_with_opacity(pass, rect, fill, border, 1.0)
    }

    /// Same as [`Self::push_panel`], faded as a whole (panel and shadow).
    pub(super) fn push_panel_with_opacity(
        &mut self,
        pass: &mut Pass<'_>,
        rect: DockPresentationRect,
        fill: [u8; 4],
        border: [u8; 4],
        opacity: f32,
    ) -> Result<(), String> {
        let raster = aurea_panel_raster::output_raster_scale(pass.scale) as f32;
        let (tex_w, tex_h) = ((rect.width * raster) as u32, (rect.height * raster) as u32);
        let radius = aurea_human_interfaces::resolve_radius(RadiusRole::Notification)
            .expect("canonical notification radius token must resolve")
            * raster;
        let revision = dock_surface_revision(
            [fill[0], fill[1], fill[2]],
            [border[0], border[1], border[2]],
            f32::from(fill[3]) / 255.0,
            radius,
            radius,
            tex_w,
            tex_h,
        );
        let panel_key = DesktopIconTextureKey {
            asset_id: "system:aurea-notification-panel",
            revision,
            pixel_size: tex_w,
        };
        if let Entry::Vacant(slot) = self.desktop_artwork_snapshots.entry(panel_key) {
            slot.insert(Some(dock_surface_snapshot(
                tex_w,
                tex_h,
                [fill[0], fill[1], fill[2]],
                [border[0], border[1], border[2]],
                f32::from(fill[3]) / 255.0,
                radius,
                radius,
            )?));
        }
        let shadow_key = DesktopIconTextureKey {
            asset_id: "system:aurea-notification-shadow",
            revision: revision ^ 0x4e4f_5449_4659,
            pixel_size: tex_w.max(tex_h) + 96,
        };
        if let Entry::Vacant(slot) = self.desktop_artwork_snapshots.entry(shadow_key) {
            slot.insert(Some(floating_panel_shadow_snapshot(
                tex_w, tex_h, radius, radius, pass.theme,
            )?));
        }
        let padding = (48.0 * pass.scale).round();
        let pad_logical = (padding / pass.scale) as f32;
        let shadow_rect = DockPresentationRect {
            x: rect.x - pad_logical,
            y: rect.y - pad_logical,
            width: rect.width + 2.0 * pad_logical,
            height: rect.height + 2.0 * pad_logical,
        };
        self.push_cached(pass, shadow_key, shadow_rect, opacity)?;
        self.push_cached(pass, panel_key, rect, opacity)
    }

    /// Uploads (if needed) and queues one cached snapshot over `rect`.
    pub(super) fn push_cached(
        &mut self,
        pass: &mut Pass<'_>,
        key: DesktopIconTextureKey,
        rect: DockPresentationRect,
        opacity: f32,
    ) -> Result<(), String> {
        let snapshot = self
            .desktop_artwork_snapshots
            .get(&key)
            .and_then(Option::as_ref)
            .cloned()
            .ok_or_else(|| "Notification snapshot is unavailable".to_owned())?;
        self.desktop_artwork_cache
            .prepare(pass.renderer, key, snapshot)
            .map_err(|error| format!("Notification upload failed: {error}"))?;
        if let Some(element) = self.desktop_artwork_cache.render_element_with_alpha(
            &key,
            (
                f64::from(rect.x) * pass.scale,
                f64::from(rect.y) * pass.scale,
            ),
            (
                (f64::from(rect.width) * pass.scale).round() as i32,
                (f64::from(rect.height) * pass.scale).round() as i32,
            ),
            pass.scale,
            opacity,
            Kind::Unspecified,
        ) {
            pass.elements.insert(0, element.into());
        }
        Ok(())
    }

    /// Draws a preloaded Fluent glyph centered in `rect` at `fraction` of its side.
    pub(super) fn push_symbol(
        &mut self,
        pass: &mut Pass<'_>,
        symbol: SymbolName,
        rect: DockPresentationRect,
        fraction: f32,
        theme: DesktopTheme,
        opacity: f32,
    ) -> Result<(), String> {
        let descriptor = fluent_symbol_asset(symbol, SymbolVariant::Regular, theme, pass.scale);
        let Some(snapshot) = self
            .desktop_artwork_snapshots
            .get(&descriptor.key)
            .and_then(Option::as_ref)
            .cloned()
        else {
            return Ok(());
        };
        self.desktop_artwork_cache
            .prepare(pass.renderer, descriptor.key, snapshot)
            .map_err(|error| format!("Notification symbol upload failed: {error}"))?;
        let side = rect.width * fraction;
        let origin = (
            f64::from(rect.x + (rect.width - side) / 2.0) * pass.scale,
            f64::from(rect.y + (rect.height - side) / 2.0) * pass.scale,
        );
        let px = (f64::from(side) * pass.scale).round() as i32;
        if let Some(element) = self.desktop_artwork_cache.render_element_with_alpha(
            &descriptor.key,
            origin,
            (px, px),
            pass.scale,
            opacity,
            Kind::Unspecified,
        ) {
            pass.elements.insert(0, element.into());
        }
        Ok(())
    }
}
