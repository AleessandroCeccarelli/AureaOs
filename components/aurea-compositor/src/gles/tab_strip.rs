// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! GLES presentation for compositor-owned tab-group strips.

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

use crate::render::RenderScene;

/// Renderer-local solid materials used by tab strips.
#[derive(Default)]
pub struct GlesTabStripCache {
    background: Option<TextureBuffer<GlesTexture>>,
    active: Option<TextureBuffer<GlesTexture>>,
}

impl GlesTabStripCache {
    fn ensure_textures(&mut self, renderer: &mut GlesRenderer) -> Result<(), String> {
        if self.background.is_none() {
            self.background = Some(
                TextureBuffer::from_memory(
                    renderer,
                    &[30, 34, 42, 238],
                    Fourcc::Abgr8888,
                    (1, 1),
                    false,
                    1,
                    Transform::Normal,
                    None,
                )
                .map_err(|error| format!("AureaOS tab-strip background upload failed: {error}"))?,
            );
        }
        if self.active.is_none() {
            self.active = Some(
                TextureBuffer::from_memory(
                    renderer,
                    &[72, 166, 255, 255],
                    Fourcc::Abgr8888,
                    (1, 1),
                    false,
                    1,
                    Transform::Normal,
                    None,
                )
                .map_err(|error| format!("AureaOS tab-strip accent upload failed: {error}"))?,
            );
        }
        Ok(())
    }

    /// Creates a compact strip and active-tab underline for each tab group.
    ///
    /// The strip is intentionally independent from client surfaces and uses
    /// output-local logical coordinates, so it remains sharp at fractional scale.
    pub fn render_elements(
        &mut self,
        renderer: &mut GlesRenderer,
        scene: &RenderScene<'_>,
        output_origin: (i32, i32),
        output_scale: f64,
    ) -> Result<Vec<TextureRenderElement<GlesTexture>>, String> {
        if !output_scale.is_finite() || output_scale <= 0.0 {
            return Ok(Vec::new());
        }
        let groups = scene.tab_groups();
        if groups.is_empty() {
            return Ok(Vec::new());
        }
        self.ensure_textures(renderer)?;
        let background = self.background.as_ref().expect("background prepared");
        let active = self.active.as_ref().expect("accent prepared");
        let mut elements = Vec::with_capacity(groups.len() * 2);

        for group in groups {
            if group.member_count < 2 || group.size.w <= 0 || group.size.h <= 0 {
                continue;
            }
            let strip_height = 30_i32.min(group.size.h);
            let strip_x = f64::from(group.location.x.saturating_sub(output_origin.0));
            let strip_y = f64::from(group.location.y.saturating_sub(output_origin.1));
            let width = group.size.w;
            let make_element =
                |texture: &TextureBuffer<GlesTexture>, x: i32, y: i32, w: i32, h: i32| {
                    TextureRenderElement::from_texture_buffer(
                        (strip_x + f64::from(x), strip_y + f64::from(y)),
                        texture,
                        Some(1.0),
                        None,
                        Some((w, h).into()),
                        Kind::Unspecified,
                    )
                };
            elements.push(make_element(background, 0, 0, width, strip_height));

            let tab_width = (width / group.member_count as i32).max(1);
            let active_x = (group.active_index as i32)
                .saturating_mul(tab_width)
                .min(width.saturating_sub(1));
            let active_width = if group.active_index + 1 == group.member_count {
                width.saturating_sub(active_x)
            } else {
                tab_width.min(width.saturating_sub(active_x))
            };
            if active_width > 0 {
                elements.push(make_element(
                    active,
                    active_x,
                    strip_height.saturating_sub(3),
                    active_width,
                    3,
                ));
            }
        }
        Ok(elements)
    }

    /// Releases the two small materials with the owning EGL context.
    pub fn clear(&mut self) {
        self.background = None;
        self.active = None;
    }
}
