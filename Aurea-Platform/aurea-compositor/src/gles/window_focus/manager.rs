// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Renderer-local ownership and composition of the keyboard focus indicator.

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
use smithay::utils::Transform;

use aurea_desktop_api::{appearance::ColorScheme, window_style::WindowFocusStyle};
use aurea_human_interfaces::resolve_color;

use crate::{desktop::DesktopTheme, render::WindowFocusPresentation};

use super::geometry::{FocusCorner, corner_pixels, corner_texture_size};

/// Owns the focused-window accent textures for one GLES context.
#[derive(Default)]
pub struct GlesWindowFocusManager {
    accent: Option<TextureBuffer<GlesTexture>>,
    corners: [Option<TextureBuffer<GlesTexture>>; 4],
    active_scheme: Option<ColorScheme>,
    active_focus_style: Option<WindowFocusStyle>,
}

impl GlesWindowFocusManager {
    fn ensure_accent(
        &mut self,
        renderer: &mut GlesRenderer,
        scheme: ColorScheme,
        focus_style: WindowFocusStyle,
    ) -> Result<(), String> {
        if self.active_scheme != Some(scheme) || self.active_focus_style != Some(focus_style) {
            self.accent = None;
            self.corners = [None, None, None, None];
            self.active_scheme = Some(scheme);
            self.active_focus_style = Some(focus_style);
        }
        let color = resolve_color(focus_style.color, scheme)
            .ok_or_else(|| "AureaOS focus color is unavailable".to_owned())?;
        let rgb = [color.red, color.green, color.blue];
        if self.accent.is_none() {
            self.accent = Some(
                TextureBuffer::from_memory(
                    renderer,
                    &[color.red, color.green, color.blue, 255],
                    Fourcc::Abgr8888,
                    (1, 1),
                    false,
                    1,
                    Transform::Normal,
                    None,
                )
                .map_err(|error| format!("Focused-window accent upload failed: {error}"))?,
            );
        }

        // Corner art is authored at 32px and scaled to the logical corner radius.
        // This keeps the visible outline at the same 2 logical px on every DPI.
        let thickness = (focus_style.border_width * corner_texture_size() as f32)
            / focus_style.corner_radius.max(1.0);
        for (index, corner) in FocusCorner::ALL.into_iter().enumerate() {
            if self.corners[index].is_none() {
                self.corners[index] = Some(
                    TextureBuffer::from_memory(
                        renderer,
                        &corner_pixels(rgb, thickness, corner),
                        Fourcc::Abgr8888,
                        (corner_texture_size(), corner_texture_size()),
                        false,
                        1,
                        Transform::Normal,
                        None,
                    )
                    .map_err(|error| {
                        format!("Focused-window rounded corner upload failed: {error}")
                    })?,
                );
            }
        }
        Ok(())
    }

    /// Renders a crisp, rounded accent frame around the keyboard-focused window.
    ///
    /// Bounds are global logical coordinates. A window is drawn only by the
    /// output that intersects its bounds; all other monitors remain neutral.
    #[expect(
        clippy::too_many_arguments,
        reason = "Each argument is an independent renderer input: GLES context, immutable focus state, theme, output geometry, scale and style."
    )]
    pub fn render_elements(
        &mut self,
        renderer: &mut GlesRenderer,
        focus: Option<WindowFocusPresentation>,
        theme: DesktopTheme,
        output_origin: (i32, i32),
        output_size: (u32, u32),
        output_scale: f64,
        focus_style: WindowFocusStyle,
    ) -> Result<Vec<TextureRenderElement<GlesTexture>>, String> {
        let Some(focus) = focus else {
            return Ok(Vec::new());
        };
        if !focus_style.enabled
            || !output_scale.is_finite()
            || output_scale <= 0.0
            || focus.size.w <= 0
            || focus.size.h <= 0
        {
            return Ok(Vec::new());
        }

        let left = focus.location.x.saturating_sub(output_origin.0);
        let top = focus.location.y.saturating_sub(output_origin.1);
        let right = left.saturating_add(focus.size.w);
        let bottom = top.saturating_add(focus.size.h);
        let logical_output_width = f64::from(output_size.0) / output_scale;
        let logical_output_height = f64::from(output_size.1) / output_scale;
        if right <= 0
            || bottom <= 0
            || f64::from(left) >= logical_output_width
            || f64::from(top) >= logical_output_height
        {
            return Ok(Vec::new());
        }

        let scheme = match theme {
            DesktopTheme::Light => ColorScheme::Light,
            DesktopTheme::Dark => ColorScheme::Dark,
        };
        self.ensure_accent(renderer, scheme, focus_style)?;
        let accent = self.accent.as_ref().expect("focus accent prepared");
        let border = (f64::from(focus_style.border_width) * output_scale)
            .round()
            .max(1.0) as i32;
        let radius = (f64::from(focus_style.corner_radius) * output_scale)
            .round()
            .max(1.0) as i32;
        let x = (f64::from(left) * output_scale).round() as i32;
        let y = (f64::from(top) * output_scale).round() as i32;
        let width = (f64::from(focus.size.w) * output_scale).round() as i32;
        let height = (f64::from(focus.size.h) * output_scale).round() as i32;
        if width <= 0 || height <= 0 {
            return Ok(Vec::new());
        }

        let mut elements = Vec::with_capacity(8);
        let mut push =
            |texture: &TextureBuffer<GlesTexture>, location: (i32, i32), size: (i32, i32)| {
                if size.0 > 0 && size.1 > 0 {
                    elements.push(TextureRenderElement::from_texture_buffer(
                        (f64::from(location.0), f64::from(location.1)),
                        texture,
                        Some(1.0),
                        None,
                        Some(size.into()),
                        Kind::Unspecified,
                    ));
                }
            };

        if width > radius * 2 && height > radius * 2 {
            push(
                accent,
                (x.saturating_add(radius), y),
                (width - radius * 2, border),
            );
            push(
                accent,
                (x.saturating_add(radius), y.saturating_add(height - border)),
                (width - radius * 2, border),
            );
            push(
                accent,
                (x, y.saturating_add(radius)),
                (border, height - radius * 2),
            );
            push(
                accent,
                (x.saturating_add(width - border), y.saturating_add(radius)),
                (border, height - radius * 2),
            );

            let corners = self.corners.each_ref();
            let positions = [
                (x, y),
                (x.saturating_add(width - radius), y),
                (x, y.saturating_add(height - radius)),
                (
                    x.saturating_add(width - radius),
                    y.saturating_add(height - radius),
                ),
            ];
            for (index, position) in positions.into_iter().enumerate() {
                if let Some(texture) = corners[index].as_ref() {
                    push(texture, position, (radius, radius));
                }
            }
        } else {
            push(accent, (x, y), (width, border.min(height)));
            push(
                accent,
                (x, y.saturating_add(height - border.min(height))),
                (width, border.min(height)),
            );
            push(accent, (x, y), (border.min(width), height));
            push(
                accent,
                (x.saturating_add(width - border.min(width)), y),
                (border.min(width), height),
            );
        }
        Ok(elements)
    }

    /// Releases the renderer-owned accent textures before EGL teardown.
    pub fn clear(&mut self) {
        self.accent = None;
        self.corners = [None, None, None, None];
        self.active_scheme = None;
        self.active_focus_style = None;
    }
}
