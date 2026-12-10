// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Renderer-local translucent window snap and split preview textures.

use smithay::backend::{
    allocator::Fourcc,
    renderer::{
        element::{
            Kind,
            texture::{TextureBuffer, TextureRenderElement},
        },
        gles::{GlesRenderer, GlesTexture},
    },
};
use smithay::utils::{Size, Transform};

use crate::{render::RenderScene, tiling::TileRect};

/// A tiny solid-color texture reused for every drag-preview rectangle.
#[derive(Default)]
pub struct GlesDragPreviewCache {
    texture: Option<TextureBuffer<GlesTexture>>,
}

impl GlesDragPreviewCache {
    fn ensure_texture(&mut self, renderer: &mut GlesRenderer) -> Result<(), String> {
        if self.texture.is_some() {
            return Ok(());
        }

        // Fluent-blue RGBA material; the render element controls its opacity
        // through a renderer-independent alpha pass.
        let pixels = [72_u8, 166, 255, 255];
        let texture = TextureBuffer::from_memory(
            renderer,
            &pixels,
            Fourcc::Abgr8888,
            (1, 1),
            false,
            1,
            Transform::Normal,
            None,
        )
        .map_err(|error| format!("AureaOS drag-preview texture upload failed: {error}"))?;
        self.texture = Some(texture);
        Ok(())
    }

    /// Builds translucent fill and crisp outline elements for the active preview.
    ///
    /// Geometry is supplied in global logical coordinates and clipped naturally
    /// by the output compositor after conversion to output-local logical space.
    pub fn render_elements(
        &mut self,
        renderer: &mut GlesRenderer,
        scene: &RenderScene<'_>,
        output_origin: (i32, i32),
        output_scale: f64,
    ) -> Result<Vec<TextureRenderElement<GlesTexture>>, String> {
        let Some(preview) = scene.drag_preview() else {
            return Ok(Vec::new());
        };
        if !output_scale.is_finite() || output_scale <= 0.0 {
            return Ok(Vec::new());
        }
        self.ensure_texture(renderer)?;
        let texture = self.texture.as_ref().expect("texture was prepared");
        let opacity = preview.opacity(std::time::Instant::now());
        let mut elements = Vec::with_capacity(10);

        let mut append_rect = |rect: TileRect, alpha: f32| {
            if rect.width <= 0 || rect.height <= 0 {
                return;
            }
            let physical_location = (
                f64::from(rect.x.saturating_sub(output_origin.0)) * output_scale,
                f64::from(rect.y.saturating_sub(output_origin.1)) * output_scale,
            );
            let physical_size = (
                (f64::from(rect.width) * output_scale)
                    .round()
                    .clamp(1.0, 16384.0) as i32,
                (f64::from(rect.height) * output_scale)
                    .round()
                    .clamp(1.0, 16384.0) as i32,
            );
            let logical_location = (
                physical_location.0 / output_scale,
                physical_location.1 / output_scale,
            );
            let logical_size: Size<i32, smithay::utils::Logical> = (
                (f64::from(physical_size.0) / output_scale).round() as i32,
                (f64::from(physical_size.1) / output_scale).round() as i32,
            )
                .into();
            elements.push(TextureRenderElement::from_texture_buffer(
                logical_location,
                texture,
                Some(alpha.clamp(0.0, 1.0)),
                None,
                Some(logical_size),
                Kind::Unspecified,
            ));
        };

        for rect in [Some(preview.primary), preview.secondary]
            .into_iter()
            .flatten()
        {
            append_rect(rect, opacity * 0.72);

            let border = 2_i32;
            let bright = (opacity + 0.34).min(0.78);
            if let Some(top) = TileRect::new(rect.x, rect.y, rect.width, border.min(rect.height)) {
                append_rect(top, bright);
            }
            if rect.height > border {
                if let Some(bottom) = TileRect::new(
                    rect.x,
                    rect.y.saturating_add(rect.height - border),
                    rect.width,
                    border,
                ) {
                    append_rect(bottom, bright);
                }
            }
            if let Some(left) = TileRect::new(rect.x, rect.y, border.min(rect.width), rect.height) {
                append_rect(left, bright);
            }
            if rect.width > border {
                if let Some(right) = TileRect::new(
                    rect.x.saturating_add(rect.width - border),
                    rect.y,
                    border,
                    rect.height,
                ) {
                    append_rect(right, bright);
                }
            }
        }

        // Snap Bar cards share the drag-preview material and output transform.
        // A brighter selected card gives immediate pointer feedback without
        // introducing a second texture cache or renderer-specific UI state.
        if let Some((bar, selected)) = preview.snap_bar {
            for card in bar.cards {
                let active = Some(card.preset) == selected;
                append_rect(card.rect, if active { 0.62 } else { 0.30 });

                // Render a miniature arrangement inside each card. Reuse the
                // exact preset geometry so the visual proportions match the
                // layout that will be applied when the user releases the drag.
                if let Some(inset) = TileRect::new(
                    card.rect.x.saturating_add(18),
                    card.rect.y.saturating_add(14),
                    card.rect.width.saturating_sub(36),
                    card.rect.height.saturating_sub(28),
                ) {
                    if let Some(zones) = card.preset.zones(inset, 4) {
                        for zone in zones {
                            append_rect(zone, if active { 0.88 } else { 0.66 });
                        }
                    }
                }

                let border = if active { 3 } else { 1 };
                let edge_alpha = if active { 0.92 } else { 0.48 };
                if let Some(top) = TileRect::new(
                    card.rect.x,
                    card.rect.y,
                    card.rect.width,
                    border.min(card.rect.height),
                ) {
                    append_rect(top, edge_alpha);
                }
                if let Some(bottom) = TileRect::new(
                    card.rect.x,
                    card.rect
                        .y
                        .saturating_add(card.rect.height.saturating_sub(border)),
                    card.rect.width,
                    border.min(card.rect.height),
                ) {
                    append_rect(bottom, edge_alpha);
                }
                if let Some(left) = TileRect::new(
                    card.rect.x,
                    card.rect.y,
                    border.min(card.rect.width),
                    card.rect.height,
                ) {
                    append_rect(left, edge_alpha);
                }
                if let Some(right) = TileRect::new(
                    card.rect
                        .x
                        .saturating_add(card.rect.width.saturating_sub(border)),
                    card.rect.y,
                    border.min(card.rect.width),
                    card.rect.height,
                ) {
                    append_rect(right, edge_alpha);
                }
            }
        }

        Ok(elements)
    }

    /// Renders the active Snap Assist zones and candidate-window outlines.
    ///
    /// The chooser is deliberately output-scoped: secondary outputs receive no
    /// overlay, while the selected zone and candidate receive stronger borders.
    pub fn render_snap_assist_elements(
        &mut self,
        renderer: &mut GlesRenderer,
        scene: &RenderScene<'_>,
        output_origin: (i32, i32),
        output_scale: f64,
    ) -> Result<Vec<TextureRenderElement<GlesTexture>>, String> {
        let Some(presentation) = scene.snap_assist() else {
            return Ok(Vec::new());
        };
        if !output_scale.is_finite() || output_scale <= 0.0 {
            return Ok(Vec::new());
        }
        let output = presentation.output;
        if output.x != output_origin.0 || output.y != output_origin.1 {
            return Ok(Vec::new());
        }
        self.ensure_texture(renderer)?;
        let texture = self.texture.as_ref().expect("texture was prepared");
        let mut elements = Vec::new();
        let mut append_rect = |rect: TileRect, alpha: f32| {
            if rect.width <= 0 || rect.height <= 0 {
                return;
            }
            let location = (
                f64::from(rect.x.saturating_sub(output_origin.0)),
                f64::from(rect.y.saturating_sub(output_origin.1)),
            );
            let size: Size<i32, smithay::utils::Logical> =
                (rect.width.max(1), rect.height.max(1)).into();
            elements.push(TextureRenderElement::from_texture_buffer(
                location,
                texture,
                Some(alpha.clamp(0.0, 1.0)),
                None,
                Some(size),
                Kind::Unspecified,
            ));
        };

        // Tint each available zone, with a stronger fill for the keyboard focus.
        for zone in &presentation.zones {
            append_rect(
                *zone,
                if *zone == presentation.selected_zone {
                    0.26
                } else {
                    0.12
                },
            );
        }

        // Candidate windows are outlined in their current locations. The
        // selected candidate gets a stronger frame so keyboard focus is clear.
        for (index, bounds) in presentation.candidate_bounds.iter().enumerate() {
            let selected = index == presentation.selected_candidate_index;
            let border = if selected { 5 } else { 2 };
            let alpha = if selected { 0.98 } else { 0.58 };
            for edge in [
                TileRect::new(bounds.x, bounds.y, bounds.width, border.min(bounds.height)),
                TileRect::new(
                    bounds.x,
                    bounds
                        .y
                        .saturating_add(bounds.height.saturating_sub(border)),
                    bounds.width,
                    border.min(bounds.height),
                ),
                TileRect::new(bounds.x, bounds.y, border.min(bounds.width), bounds.height),
                TileRect::new(
                    bounds.x.saturating_add(bounds.width.saturating_sub(border)),
                    bounds.y,
                    border.min(bounds.width),
                    bounds.height,
                ),
            ]
            .into_iter()
            .flatten()
            {
                append_rect(edge, alpha);
            }
        }

        // A crisp outline around the active target keeps the intended drop
        // destination visible even when the client has not acknowledged XDG
        // configure yet.
        let zone = presentation.selected_zone;
        let border = 5;
        for edge in [
            TileRect::new(zone.x, zone.y, zone.width, border.min(zone.height)),
            TileRect::new(
                zone.x,
                zone.y.saturating_add(zone.height.saturating_sub(border)),
                zone.width,
                border.min(zone.height),
            ),
            TileRect::new(zone.x, zone.y, border.min(zone.width), zone.height),
            TileRect::new(
                zone.x.saturating_add(zone.width.saturating_sub(border)),
                zone.y,
                border.min(zone.width),
                zone.height,
            ),
        ]
        .into_iter()
        .flatten()
        {
            append_rect(edge, 1.0);
        }

        Ok(elements)
    }

    /// Releases the renderer-local texture when a DRM output is torn down.
    pub fn clear(&mut self) {
        self.texture = None;
    }
}
