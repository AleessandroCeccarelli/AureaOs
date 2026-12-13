// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! GLES rendering for the single keyboard-focused toplevel.

use smithay::backend::{
    allocator::Fourcc,
    renderer::{
        element::{Kind, texture::{TextureBuffer, TextureRenderElement}},
        gles::{GlesRenderer, GlesTexture},
    },
};
use smithay::utils::Transform;

use aurea_desktop_api::appearance::{ColorScheme, SemanticColorRole};
use aurea_human_interfaces::resolve_color;

use crate::{desktop::DesktopTheme, render::WindowFocusPresentation};

const FOCUS_BORDER_LOGICAL: i32 = 2;
const FOCUS_CORNER_LOGICAL: i32 = 10;
const CORNER_TEXTURE_SIZE: usize = 32;

/// One corner orientation in the focused-window outline texture.
#[derive(Clone, Copy)]
enum FocusCorner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl FocusCorner {
    const ALL: [Self; 4] = [
        Self::TopLeft,
        Self::TopRight,
        Self::BottomLeft,
        Self::BottomRight,
    ];

    fn center(self) -> (f32, f32) {
        let edge = CORNER_TEXTURE_SIZE as f32;
        match self {
            Self::TopLeft => (edge, edge),
            Self::TopRight => (0.0, edge),
            Self::BottomLeft => (edge, 0.0),
            Self::BottomRight => (0.0, 0.0),
        }
    }
}

/// Owns the focused-window accent textures for one GLES context.
#[derive(Default)]
pub struct GlesWindowFocusManager {
    accent: Option<TextureBuffer<GlesTexture>>,
    corners: [Option<TextureBuffer<GlesTexture>>; 4],
    active_scheme: Option<ColorScheme>,
}

impl GlesWindowFocusManager {
    fn corner_pixels(color: [u8; 3], thickness: f32, corner: FocusCorner) -> Vec<u8> {
        let (center_x, center_y) = corner.center();
        let radius = CORNER_TEXTURE_SIZE as f32;
        let mut pixels = vec![0_u8; CORNER_TEXTURE_SIZE * CORNER_TEXTURE_SIZE * 4];
        for y in 0..CORNER_TEXTURE_SIZE {
            for x in 0..CORNER_TEXTURE_SIZE {
                let px = x as f32 + 0.5;
                let py = y as f32 + 0.5;
                let distance = ((px - center_x).powi(2) + (py - center_y).powi(2)).sqrt();
                let coverage = (thickness * 0.5 + 0.5 - (distance - radius).abs())
                    .clamp(0.0, 1.0);
                if coverage <= 0.0 {
                    continue;
                }
                let alpha = (coverage * 255.0).round() as u8;
                let offset = (y * CORNER_TEXTURE_SIZE + x) * 4;
                pixels[offset..offset + 4].copy_from_slice(&[
                    (u16::from(color[0]) * u16::from(alpha) / 255) as u8,
                    (u16::from(color[1]) * u16::from(alpha) / 255) as u8,
                    (u16::from(color[2]) * u16::from(alpha) / 255) as u8,
                    alpha,
                ]);
            }
        }
        pixels
    }

    fn ensure_accent(
        &mut self,
        renderer: &mut GlesRenderer,
        scheme: ColorScheme,
        _scale: f64,
    ) -> Result<(), String> {
        if self.active_scheme != Some(scheme) {
            self.accent = None;
            self.corners = [None, None, None, None];
            self.active_scheme = Some(scheme);
        }
        let color = resolve_color(SemanticColorRole::PrimaryAccent, scheme)
            .ok_or_else(|| "AureaOS primary accent color is unavailable".to_owned())?;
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
        // Keep its stroke proportional so the visible border remains 2 logical px.
        let thickness = (FOCUS_BORDER_LOGICAL as f32 * CORNER_TEXTURE_SIZE as f32)
            / FOCUS_CORNER_LOGICAL as f32;
        for (index, corner) in FocusCorner::ALL.into_iter().enumerate() {
            if self.corners[index].is_none() {
                self.corners[index] = Some(
                    TextureBuffer::from_memory(
                        renderer,
                        &Self::corner_pixels(rgb, thickness, corner),
                        Fourcc::Abgr8888,
                        (CORNER_TEXTURE_SIZE as i32, CORNER_TEXTURE_SIZE as i32),
                        false,
                        1,
                        Transform::Normal,
                        None,
                    )
                    .map_err(|error| format!("Focused-window rounded corner upload failed: {error}"))?,
                );
            }
        }
        Ok(())
    }

    /// Renders a crisp, rounded accent frame around the keyboard-focused window.
    ///
    /// Bounds are global logical coordinates. A window is drawn only by the
    /// output that intersects its bounds; all other monitors remain neutral.
    pub fn render_elements(
        &mut self,
        renderer: &mut GlesRenderer,
        focus: Option<WindowFocusPresentation>,
        theme: DesktopTheme,
        output_origin: (i32, i32),
        output_size: (u32, u32),
        output_scale: f64,
    ) -> Result<Vec<TextureRenderElement<GlesTexture>>, String> {
        let Some(focus) = focus else {
            return Ok(Vec::new());
        };
        if !output_scale.is_finite()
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
        self.ensure_accent(renderer, scheme, output_scale)?;
        let accent = self.accent.as_ref().expect("focus accent prepared");
        let border = (f64::from(FOCUS_BORDER_LOGICAL) * output_scale).round().max(1.0) as i32;
        let radius = (f64::from(FOCUS_CORNER_LOGICAL) * output_scale).round().max(1.0) as i32;
        let x = (f64::from(left) * output_scale).round() as i32;
        let y = (f64::from(top) * output_scale).round() as i32;
        let width = (f64::from(focus.size.w) * output_scale).round() as i32;
        let height = (f64::from(focus.size.h) * output_scale).round() as i32;
        if width <= 0 || height <= 0 {
            return Ok(Vec::new());
        }

        let mut elements = Vec::with_capacity(8);
        let mut push = |texture: &TextureBuffer<GlesTexture>, location: (i32, i32), size: (i32, i32)| {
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
            push(accent, (x.saturating_add(radius), y), (width - radius * 2, border));
            push(
                accent,
                (x.saturating_add(radius), y.saturating_add(height - border)),
                (width - radius * 2, border),
            );
            push(accent, (x, y.saturating_add(radius)), (border, height - radius * 2));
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
                (x.saturating_add(width - radius), y.saturating_add(height - radius)),
            ];
            for (index, position) in positions.into_iter().enumerate() {
                if let Some(texture) = corners[index].as_ref() {
                    push(texture, position, (radius, radius));
                }
            }
        } else {
            push(accent, (x, y), (width, border.min(height)));
            push(accent, (x, y.saturating_add(height - border.min(height))), (width, border.min(height)));
            push(accent, (x, y), (border.min(width), height));
            push(accent, (x.saturating_add(width - border.min(width)), y), (border.min(width), height));
        }
        Ok(elements)
    }

    /// Releases the renderer-owned accent textures before EGL teardown.
    pub fn clear(&mut self) {
        self.accent = None;
        self.corners = [None, None, None, None];
        self.active_scheme = None;
    }
}
