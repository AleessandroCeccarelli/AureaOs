// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Renderer-local GLES texture for the compositor-owned fallback arrow cursor.

use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{
            element::{Kind, texture::{TextureBuffer, TextureRenderElement}},
            gles::{GlesRenderer, GlesTexture},
        },
    },
    utils::{Logical, Size, Transform},
};

use crate::{
    render::{RenderScene, cursor::{DEFAULT_CURSOR_HEIGHT, DEFAULT_CURSOR_HOTSPOT, DEFAULT_CURSOR_WIDTH, default_cursor_snapshot}},
    renderer::RenderTarget,
};

/// One static high-contrast fallback arrow uploaded into one EGL context.
pub struct GlesNativeCursorTexture {
    buffer: TextureBuffer<GlesTexture>,
}

impl GlesNativeCursorTexture {
    /// Uploads the built-in arrow once for this output's GLES renderer.
    pub fn new(renderer: &mut GlesRenderer) -> Result<Self, String> {
        let snapshot = default_cursor_snapshot()
            .map_err(|error| format!("AureaOS fallback cursor rasterization failed: {error}"))?;
        let width = i32::try_from(snapshot.width())
            .map_err(|_| "Cursor width exceeds GLES texture limits")?;
        let height = i32::try_from(snapshot.height())
            .map_err(|_| "Cursor height exceeds GLES texture limits")?;
        let buffer = TextureBuffer::from_memory(
            renderer,
            snapshot.pixels(),
            Fourcc::Abgr8888,
            (width, height),
            false,
            1,
            Transform::Normal,
            None,
        )
        .map_err(|error| format!("GLES fallback cursor texture upload failed: {error}"))?;

        Ok(Self { buffer })
    }

    /// Creates a topmost cursor element in this output's physical coordinate space.
    pub fn render_element(
        &self,
        scene: &RenderScene<'_>,
        target: &RenderTarget,
    ) -> Option<TextureRenderElement<GlesTexture>> {
        let (location, size) = cursor_geometry(scene, target)?;
        Some(TextureRenderElement::from_texture_buffer(
            location,
            &self.buffer,
            None,
            None,
            Some(size),
            Kind::Cursor,
        ))
    }
}

/// Resolves pointer anchoring, user scale and output scale without GPU access.
fn cursor_geometry(
    scene: &RenderScene<'_>,
    target: &RenderTarget,
) -> Option<((f64, f64), Size<i32, Logical>)> {
    let pointer = scene.native_cursor_pointer_location()?;
    let output_scale = target.effective_scale();
    if !output_scale.is_finite() || output_scale <= 0.0 {
        return None;
    }

    let cursor_scale = scene.native_cursor_scale();
    if !cursor_scale.is_finite() || cursor_scale <= 0.0 {
        return None;
    }

    let origin = target.logical_origin();
    let logical_x = pointer.x - f64::from(DEFAULT_CURSOR_HOTSPOT.0) * cursor_scale;
    let logical_y = pointer.y - f64::from(DEFAULT_CURSOR_HOTSPOT.1) * cursor_scale;
    let location = (
        (logical_x - f64::from(origin.0)) * output_scale,
        (logical_y - f64::from(origin.1)) * output_scale,
    );
    let size: Size<i32, Logical> = (
        (f64::from(DEFAULT_CURSOR_WIDTH) * cursor_scale).round() as i32,
        (f64::from(DEFAULT_CURSOR_HEIGHT) * cursor_scale).round() as i32,
    )
        .into();

    if !location.0.is_finite()
        || !location.1.is_finite()
        || size.w <= 0
        || size.h <= 0
    {
        return None;
    }

    Some((location, size))
}

#[cfg(test)]
mod tests {
    use super::cursor_geometry;
    use crate::{
        render::RenderScene,
        renderer::RenderTarget,
        window_manager::WindowManager,
        output::{DisplayOutput, OutputMode},
    };
    use smithay::{
        input::pointer::CursorImageStatus,
        utils::{Logical, Point},
    };

    fn scene<'a>(
        windows: &'a WindowManager,
        pointer: (f64, f64),
        cursor_scale: f64,
    ) -> RenderScene<'a> {
        RenderScene::from_window_manager(windows).with_cursor(
            &CursorImageStatus::default_named(),
            Some(Point::<f64, Logical>::from(pointer)),
            cursor_scale,
        )
    }

    fn target(origin: (i32, i32), scale: u32) -> RenderTarget {
        let mode = OutputMode::new(1920, 1080, 60_000).unwrap();
        let output = DisplayOutput::new(1, "DP-1", vec![mode], mode, scale).unwrap();
        RenderTarget::from_output(&output, origin).unwrap()
    }

    #[test]
    fn cursor_hotspot_is_anchored_and_scaled_on_a_hidpi_output() {
        let windows = WindowManager::new();
        let scene = scene(&windows, (100.0, 80.0), 1.0);
        let (location, size) = cursor_geometry(&scene, &target((0, 0), 2)).unwrap();

        assert_eq!(location, (190.0, 154.0));
        assert_eq!((size.w, size.h), (32, 32));
    }

    #[test]
    fn enlarged_cursor_keeps_its_hotspot_under_the_pointer() {
        let windows = WindowManager::new();
        let scene = scene(&windows, (100.0, 80.0), 2.0);
        let (location, size) = cursor_geometry(&scene, &target((0, 0), 1)).unwrap();

        assert_eq!(location, (90.0, 74.0));
        assert_eq!((size.w, size.h), (64, 64));
    }

    #[test]
    fn cursor_coordinates_are_relative_to_the_target_output() {
        let windows = WindowManager::new();
        let scene = scene(&windows, (2100.0, 80.0), 1.0);
        let (location, _) = cursor_geometry(&scene, &target((1920, 0), 1)).unwrap();

        assert_eq!(location, (175.0, 77.0));
    }
}
