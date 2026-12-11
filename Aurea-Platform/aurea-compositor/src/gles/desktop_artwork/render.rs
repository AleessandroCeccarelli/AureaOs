// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Creates logical, output-local render elements from uploaded artwork textures.

use smithay::{
    backend::renderer::{
        element::{Kind, texture::TextureRenderElement},
        gles::{GlesRenderer, GlesTexture},
    },
    utils::Size,
};

use super::GlesDesktopArtworkCache;

impl GlesDesktopArtworkCache {
    /// Creates an output-local texture element for a previously uploaded asset.
    pub(crate) fn render_element(
        &self,
        key: &crate::desktop::DesktopIconTextureKey,
        location: (f64, f64),
        size: (i32, i32),
        output_scale: f64,
        kind: Kind,
    ) -> Option<TextureRenderElement<GlesTexture>> {
        self.render_element_with_alpha(key, location, size, output_scale, 1.0, kind)
    }

    /// Creates an output-local texture element with compositor-controlled opacity.
    pub(crate) fn render_element_with_alpha(
        &self,
        key: &crate::desktop::DesktopIconTextureKey,
        location: (f64, f64),
        size: (i32, i32),
        output_scale: f64,
        alpha: f32,
        kind: Kind,
    ) -> Option<TextureRenderElement<GlesTexture>> {
        if size.0 <= 0
            || size.1 <= 0
            || !location.0.is_finite()
            || !location.1.is_finite()
            || !output_scale.is_finite()
            || output_scale <= 0.0
            || !alpha.is_finite()
        {
            return None;
        }

        let artwork = self.textures.get(key)?;
        let location = (location.0 / output_scale, location.1 / output_scale);
        let size: Size<i32, smithay::utils::Logical> = (
            (f64::from(size.0) / output_scale).round() as i32,
            (f64::from(size.1) / output_scale).round() as i32,
        )
            .into();
        Some(TextureRenderElement::from_texture_buffer(
            location,
            &artwork.buffer,
            Some(alpha.clamp(0.0, 1.0)),
            None,
            Some(size),
            kind,
        ))
    }
}
