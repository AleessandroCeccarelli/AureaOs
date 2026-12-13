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

use aurea_desktop_api::appearance::{ColorScheme, SemanticColorRole};
use aurea_human_interfaces::resolve_color;

use crate::{desktop::DesktopTheme, render::RenderScene, tiling::TileRect};

fn primary_accent(theme: DesktopTheme) -> [u8; 4] {
    let scheme = match theme {
        DesktopTheme::Light => ColorScheme::Light,
        DesktopTheme::Dark => ColorScheme::Dark,
    };
    let color = resolve_color(SemanticColorRole::PrimaryAccent, scheme)
        .expect("canonical AureaOS primary accent token must resolve");
    [color.red, color.green, color.blue, color.alpha]
}

/// Produces scanline rectangles for a rounded rectangle without introducing
/// renderer-specific geometry. The same geometry is used for fills and borders.
fn rounded_fill_segments(rect: TileRect, radius: i32) -> Vec<TileRect> {
    if rect.width <= 0 || rect.height <= 0 {
        return Vec::new();
    }
    let radius = radius.max(0).min(rect.width / 2).min(rect.height / 2);
    let radius_squared = i64::from(radius) * i64::from(radius);
    (0..rect.height)
        .filter_map(|row| {
            let from_top = row;
            let from_bottom = rect.height - 1 - row;
            let corner_y = from_top.min(from_bottom);
            let inset = if radius > 0 && corner_y < radius {
                let dy = i64::from(radius - corner_y);
                let remaining = (radius_squared - dy * dy).max(0);
                radius - (remaining as f64).sqrt().floor() as i32
            } else {
                0
            };
            TileRect::new(
                rect.x.saturating_add(inset),
                rect.y.saturating_add(row),
                rect.width.saturating_sub(inset.saturating_mul(2)),
                1,
            )
        })
        .collect()
}

fn rounded_outline_segments(rect: TileRect, radius: i32, thickness: i32) -> Vec<TileRect> {
    if rect.width <= 0 || rect.height <= 0 || thickness <= 0 {
        return Vec::new();
    }
    let radius = radius.max(0).min(rect.width / 2).min(rect.height / 2);
    let thickness = thickness.min(rect.width / 2).min(rect.height / 2).max(1);
    let inner = TileRect::new(
        rect.x.saturating_add(thickness),
        rect.y.saturating_add(thickness),
        rect.width.saturating_sub(thickness.saturating_mul(2)),
        rect.height.saturating_sub(thickness.saturating_mul(2)),
    );
    let inner_radius = radius.saturating_sub(thickness).max(0);
    let inner_rows = inner.map(|bounds| rounded_fill_segments(bounds, inner_radius));
    let mut segments = Vec::new();
    for outer in rounded_fill_segments(rect, radius) {
        let row = outer.y.saturating_sub(rect.y);
        if row < thickness || row >= rect.height.saturating_sub(thickness) {
            segments.push(outer);
            continue;
        }
        if inner.is_none() {
            segments.push(outer);
            continue;
        }
        if let Some(inner_row) = inner_rows
            .as_ref()
            .and_then(|rows| rows.get((row - thickness) as usize))
        {
            if inner_row.x > outer.x
                && let Some(left) =
                    TileRect::new(outer.x, outer.y, inner_row.x.saturating_sub(outer.x), 1)
            {
                segments.push(left);
            }
            let right_start = inner_row.x.saturating_add(inner_row.width);
            let right_end = outer.x.saturating_add(outer.width);
            if right_end > right_start
                && let Some(right) = TileRect::new(
                    right_start,
                    outer.y,
                    right_end.saturating_sub(right_start),
                    1,
                )
            {
                segments.push(right);
            }
        } else {
            segments.push(outer);
        }
    }
    segments
}

fn push_preview_rect(
    elements: &mut Vec<TextureRenderElement<GlesTexture>>,
    texture: &TextureBuffer<GlesTexture>,
    rect: TileRect,
    output_origin: (i32, i32),
    output_scale: f64,
    alpha: f32,
) {
    if rect.width <= 0 || rect.height <= 0 || !output_scale.is_finite() || output_scale <= 0.0 {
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
}

fn push_surface_rect(
    elements: &mut Vec<TextureRenderElement<GlesTexture>>,
    texture: &TextureBuffer<GlesTexture>,
    rect: TileRect,
    output_origin: (i32, i32),
    alpha: f32,
) {
    if rect.width <= 0 || rect.height <= 0 {
        return;
    }
    let location = (
        f64::from(rect.x.saturating_sub(output_origin.0)),
        f64::from(rect.y.saturating_sub(output_origin.1)),
    );
    let size: Size<i32, smithay::utils::Logical> = (rect.width.max(1), rect.height.max(1)).into();
    elements.push(TextureRenderElement::from_texture_buffer(
        location,
        texture,
        Some(alpha.clamp(0.0, 1.0)),
        None,
        Some(size),
        Kind::Unspecified,
    ));
}

/// A tiny solid-color texture reused for every drag-preview rectangle.
#[derive(Default)]
pub struct GlesDragPreviewCache {
    texture: Option<TextureBuffer<GlesTexture>>,
    surface_texture: Option<TextureBuffer<GlesTexture>>,
    surface_policy: Option<(DesktopTheme, bool)>,
    theme: Option<DesktopTheme>,
}

impl GlesDragPreviewCache {
    fn ensure_texture(
        &mut self,
        renderer: &mut GlesRenderer,
        theme: DesktopTheme,
    ) -> Result<(), String> {
        // The same overlay texture is shared by drag previews and Snap Assist.
        // Recreate it when the desktop scheme changes so no stale accent leaks
        // across a live light/dark theme switch.
        if self.theme != Some(theme) {
            self.texture = None;
            self.surface_texture = None;
            self.surface_policy = None;
            self.theme = Some(theme);
        }
        if self.texture.is_some() {
            return Ok(());
        }

        // Resolve the shared Fluent accent token instead of embedding a
        // renderer-local blue that could diverge from native desktop surfaces.
        let pixels = primary_accent(theme);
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

    fn ensure_surface_texture(
        &mut self,
        renderer: &mut GlesRenderer,
        theme: DesktopTheme,
        reduced_transparency: bool,
    ) -> Result<(), String> {
        if self.surface_texture.is_some()
            && self.surface_policy == Some((theme, reduced_transparency))
        {
            return Ok(());
        }
        self.surface_texture = None;
        let scheme = match theme {
            DesktopTheme::Light => ColorScheme::Light,
            DesktopTheme::Dark => ColorScheme::Dark,
        };
        let role = if reduced_transparency {
            SemanticColorRole::StrongSurface
        } else {
            SemanticColorRole::ElevatedSurface
        };
        let color = resolve_color(role, scheme)
            .expect("canonical AureaOS elevated surface token must resolve");
        let pixels = [color.red, color.green, color.blue, color.alpha];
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
        .map_err(|error| format!("AureaOS Snap Bar surface texture upload failed: {error}"))?;
        self.surface_texture = Some(texture);
        self.surface_policy = Some((theme, reduced_transparency));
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
        self.ensure_texture(renderer, scene.context_menu_theme())?;
        let reduced_motion = scene.reduced_motion();
        let reduced_transparency = scene.reduced_transparency();
        self.ensure_surface_texture(renderer, scene.context_menu_theme(), reduced_transparency)?;
        let texture = self.texture.as_ref().expect("texture was prepared");
        let surface_texture = self
            .surface_texture
            .as_ref()
            .expect("surface texture was prepared");
        let opacity = preview.opacity(std::time::Instant::now(), reduced_motion);
        let mut elements = Vec::with_capacity(96);

        // The primary destination is the decision anchor: give it a
        // stronger Fluent-blue surface, while secondary zones stay quieter.
        for (rect, is_primary) in [(Some(preview.primary), true), (preview.secondary, false)] {
            let Some(rect) = rect else {
                continue;
            };
            if is_primary
                && let Some(halo) = TileRect::new(
                    rect.x.saturating_sub(4),
                    rect.y.saturating_sub(4),
                    rect.width.saturating_add(8),
                    rect.height.saturating_add(8),
                )
            {
                for segment in rounded_outline_segments(halo, 22, 2) {
                    push_preview_rect(
                        &mut elements,
                        texture,
                        segment,
                        output_origin,
                        output_scale,
                        opacity * 0.24,
                    );
                }
            }
            for segment in rounded_fill_segments(rect, 18) {
                push_preview_rect(
                    &mut elements,
                    texture,
                    segment,
                    output_origin,
                    output_scale,
                    opacity * if is_primary { 0.78 } else { 0.42 },
                );
            }
            let bright = if is_primary {
                (opacity + 0.38).min(0.92)
            } else {
                (opacity + 0.18).min(0.58)
            };
            for segment in rounded_outline_segments(rect, 18, if is_primary { 3 } else { 2 }) {
                push_preview_rect(
                    &mut elements,
                    texture,
                    segment,
                    output_origin,
                    output_scale,
                    bright,
                );
            }
        }

        // Snap Bar cards share the drag-preview material and output transform.
        // Their entrance has its own full-range opacity: the compact edge-snap
        // preview intentionally uses a much lower steady-state alpha.
        if let Some((bar, selected)) = preview.snap_bar {
            let selection_progress =
                preview.snap_bar_selection_progress(std::time::Instant::now(), reduced_motion);
            let elapsed = std::time::Instant::now()
                .saturating_duration_since(preview.started_at)
                .as_secs_f32();
            let progress = (elapsed / 0.18).clamp(0.0, 1.0);
            let bar_opacity = if reduced_motion {
                1.0
            } else {
                1.0 - (1.0 - progress).powi(2)
            };

            // Give the six cards one shared floating surface. Without this
            // backing, the thumbnails read as detached outlines over the
            // desktop instead of a single native Snap Bar control.
            if let Some(shadow) = TileRect::new(
                bar.bounds.x,
                bar.bounds.y.saturating_add(5),
                bar.bounds.width,
                bar.bounds.height,
            ) {
                for segment in rounded_fill_segments(shadow, 18) {
                    push_surface_rect(
                        &mut elements,
                        surface_texture,
                        segment,
                        output_origin,
                        bar_opacity * 0.16,
                    );
                }
            }
            for segment in rounded_fill_segments(bar.bounds, 18) {
                push_surface_rect(
                    &mut elements,
                    surface_texture,
                    segment,
                    output_origin,
                    bar_opacity * if reduced_transparency { 1.0 } else { 0.22 },
                );
            }
            for segment in rounded_outline_segments(bar.bounds, 18, 1) {
                push_preview_rect(
                    &mut elements,
                    texture,
                    segment,
                    output_origin,
                    output_scale,
                    bar_opacity * 0.52,
                );
            }

            for card in bar.cards {
                let active = Some(card.preset) == selected;
                if let Some(shadow) = TileRect::new(
                    card.rect.x,
                    card.rect.y.saturating_add(if active { 3 } else { 2 }),
                    card.rect.width,
                    card.rect.height,
                ) {
                    for segment in rounded_fill_segments(shadow, 12) {
                        push_surface_rect(
                            &mut elements,
                            surface_texture,
                            segment,
                            output_origin,
                            bar_opacity * if active { 0.28 } else { 0.18 },
                        );
                    }
                }
                for segment in rounded_fill_segments(card.rect, 12) {
                    let selected_fill = 0.52 + 0.20 * selection_progress;
                    push_surface_rect(
                        &mut elements,
                        surface_texture,
                        segment,
                        output_origin,
                        bar_opacity
                            * if reduced_transparency {
                                1.0
                            } else if active {
                                selected_fill
                            } else {
                                0.62
                            },
                    );
                }

                // Reserve a dedicated caption strip beneath the miniature arrangement.
                // Reuse the exact preset geometry so the visual proportions
                // match the layout applied when the user releases the drag.
                if let Some(inset) = TileRect::new(
                    card.rect.x.saturating_add(12),
                    card.rect.y.saturating_add(8),
                    card.rect.width.saturating_sub(24),
                    card.rect.height.saturating_sub(36),
                ) && let Some(zones) = card.preset.zones(inset, 4)
                {
                    for zone in zones {
                        // A tiny offset underlay gives each miniature pane
                        // separation and depth without turning the diagram into
                        // a stack of heavy borders.
                        if let Some(shadow) = TileRect::new(
                            zone.x.saturating_add(1),
                            zone.y.saturating_add(2),
                            zone.width,
                            zone.height,
                        ) {
                            for segment in rounded_fill_segments(shadow, 3) {
                                push_preview_rect(
                                    &mut elements,
                                    texture,
                                    segment,
                                    output_origin,
                                    output_scale,
                                    bar_opacity * if active { 0.30 } else { 0.20 },
                                );
                            }
                        }
                        for segment in rounded_fill_segments(zone, 3) {
                            push_preview_rect(
                                &mut elements,
                                texture,
                                segment,
                                output_origin,
                                output_scale,
                                bar_opacity * if active { 0.96 } else { 0.76 },
                            );
                        }
                        // The upper hairline catches light like a Fluent card;
                        // the full outline remains subtle in inactive layouts.
                        if let Some(highlight) = TileRect::new(
                            zone.x.saturating_add(1),
                            zone.y.saturating_add(1),
                            zone.width.saturating_sub(2),
                            1,
                        ) {
                            push_preview_rect(
                                &mut elements,
                                texture,
                                highlight,
                                output_origin,
                                output_scale,
                                bar_opacity * if active { 0.92 } else { 0.62 },
                            );
                        }
                        for edge in rounded_outline_segments(zone, 3, 1) {
                            push_preview_rect(
                                &mut elements,
                                texture,
                                edge,
                                output_origin,
                                output_scale,
                                bar_opacity * if active { 0.90 } else { 0.48 },
                            );
                        }
                    }
                }

                let border = if active { 3 } else { 1 };
                let selected_edge = 0.68 + 0.32 * selection_progress;
                let edge_alpha = bar_opacity * if active { selected_edge } else { 0.58 };
                for segment in rounded_outline_segments(card.rect, 12, border) {
                    push_preview_rect(
                        &mut elements,
                        texture,
                        segment,
                        output_origin,
                        output_scale,
                        edge_alpha,
                    );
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
        self.ensure_texture(renderer, scene.context_menu_theme())?;
        let texture = self.texture.as_ref().expect("texture was prepared");
        let mut elements = Vec::new();

        // Tint each available zone, with a stronger fill for the keyboard focus.
        for zone in &presentation.zones {
            for segment in rounded_fill_segments(*zone, 18) {
                push_preview_rect(
                    &mut elements,
                    texture,
                    segment,
                    output_origin,
                    output_scale,
                    if *zone == presentation.selected_zone {
                        0.26
                    } else {
                        0.12
                    },
                );
            }
        }

        // Candidate windows are outlined in their current locations. The
        // selected candidate gets a stronger frame so keyboard focus is clear.
        for (index, bounds) in presentation.candidate_bounds.iter().enumerate() {
            let selected = index == presentation.selected_candidate_index;
            if selected
                && let Some(halo) = TileRect::new(
                    bounds.x.saturating_sub(4),
                    bounds.y.saturating_sub(4),
                    bounds.width.saturating_add(8),
                    bounds.height.saturating_add(8),
                )
            {
                // A soft outer lift separates the focused window from busy
                // desktop content; the inner edge below remains crisp.
                for edge in rounded_outline_segments(halo, 18, 2) {
                    push_preview_rect(
                        &mut elements,
                        texture,
                        edge,
                        output_origin,
                        output_scale,
                        0.24,
                    );
                }
            }
            let border = if selected { 5 } else { 2 };
            let alpha = if selected { 0.98 } else { 0.48 };
            for edge in rounded_outline_segments(*bounds, 14, border) {
                push_preview_rect(
                    &mut elements,
                    texture,
                    edge,
                    output_origin,
                    output_scale,
                    alpha,
                );
            }
        }

        // A crisp outline around the active target keeps the intended drop
        // destination visible even when the client has not acknowledged XDG
        // configure yet.
        let zone = presentation.selected_zone;
        if let Some(halo) = TileRect::new(
            zone.x.saturating_sub(5),
            zone.y.saturating_sub(5),
            zone.width.saturating_add(10),
            zone.height.saturating_add(10),
        ) {
            for edge in rounded_outline_segments(halo, 23, 2) {
                push_preview_rect(
                    &mut elements,
                    texture,
                    edge,
                    output_origin,
                    output_scale,
                    0.22,
                );
            }
        }
        for edge in rounded_outline_segments(zone, 18, 5) {
            push_preview_rect(
                &mut elements,
                texture,
                edge,
                output_origin,
                output_scale,
                1.0,
            );
        }

        Ok(elements)
    }

    /// Releases the renderer-local texture when a DRM output is torn down.
    pub fn clear(&mut self) {
        self.texture = None;
    }
}
