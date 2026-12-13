// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! GLES rendering for the single keyboard-focused toplevel.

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

use aurea_desktop_api::appearance::{ColorScheme, SemanticColorRole};
use aurea_human_interfaces::resolve_color;

use crate::{desktop::DesktopTheme, render::WindowFocusPresentation};

const FOCUS_BORDER_LOGICAL: i32 = 2;

/// Owns the focused-window accent texture for one GLES context.
#[derive(Default)]
pub struct GlesWindowFocusManager {
    accent: Option<TextureBuffer<GlesTexture>>,
    active_scheme: Option<ColorScheme>,
}

impl GlesWindowFocusManager {
    fn ensure_accent(
        &mut self,
        renderer: &mut GlesRenderer,
        scheme: ColorScheme,
    ) -> Result<(), String> {
        if self.active_scheme != Some(scheme) {
            self.accent = None;
            self.active_scheme = Some(scheme);
        }
        if self.accent.is_none() {
            let color = resolve_color(SemanticColorRole::PrimaryAccent, scheme)
                .ok_or_else(|| "AureaOS primary accent color is unavailable".to_owned())?;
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
        Ok(())
    }

    /// Renders a crisp accent frame around the keyboard-focused window.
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
        self.ensure_accent(renderer, scheme)?;
        let accent = self.accent.as_ref().expect("focus accent prepared");
        let border = (f64::from(FOCUS_BORDER_LOGICAL) * output_scale)
            .round()
            .max(1.0) as i32;
        let x = (f64::from(left) * output_scale).round() as i32;
        let y = (f64::from(top) * output_scale).round() as i32;
        let width = (f64::from(focus.size.w) * output_scale).round() as i32;
        let height = (f64::from(focus.size.h) * output_scale).round() as i32;
        if width <= 0 || height <= 0 {
            return Ok(Vec::new());
        }

        let mut elements = Vec::with_capacity(4);
        let mut push = |location: (i32, i32), size: (i32, i32)| {
            if size.0 > 0 && size.1 > 0 {
                elements.push(TextureRenderElement::from_texture_buffer(
                    (f64::from(location.0), f64::from(location.1)),
                    accent,
                    Some(1.0),
                    None,
                    Some(size.into()),
                    Kind::Unspecified,
                ));
            }
        };
        push((x, y), (width, border));
        push((x, y.saturating_add(height - border)), (width, border));
        push(
            (x, y.saturating_add(border)),
            (border, height.saturating_sub(2 * border)),
        );
        push(
            (x.saturating_add(width - border), y.saturating_add(border)),
            (border, height.saturating_sub(2 * border)),
        );
        Ok(elements)
    }

    /// Releases the renderer-owned accent texture before EGL teardown.
    pub fn clear(&mut self) {
        self.accent = None;
        self.active_scheme = None;
    }
}
