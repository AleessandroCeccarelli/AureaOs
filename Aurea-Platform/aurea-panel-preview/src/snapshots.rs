// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Panel Preview
// Copyright (C) 2026 Alessandro Ceccarelli

//! Glue between the preview scenes, the local text adapter and `aurea-panel-raster`.

use std::sync::{Arc, OnceLock};

use aurea_desktop_api::appearance::SemanticColorRole;
use aurea_human_interfaces::localization::Locale;
use aurea_human_interfaces::{MaterialRole, resolve_material};
use aurea_panel_raster::{InkExtent, PanelStyle, RasterSurface, TextPainter, TextRun, ink_extent};

use crate::buffer::ShmBufferSnapshot;
use crate::theme::DesktopTheme;

struct PreviewTextPainter {
    backend: OnceLock<Result<crate::text::PreviewFontBackend, String>>,
}

impl Default for PreviewTextPainter {
    fn default() -> Self {
        Self {
            backend: OnceLock::new(),
        }
    }
}

impl TextPainter for PreviewTextPainter {
    fn draw(
        &self,
        pixels: &mut [u8],
        size: (usize, usize),
        run: &TextRun<'_>,
    ) -> Result<(), String> {
        let backend = self
            .backend
            .get_or_init(crate::text::PreviewFontBackend::load)
            .as_ref()
            .map_err(Clone::clone)?;
        crate::text::draw(
            backend,
            pixels,
            size,
            run.text,
            run.origin_x,
            run.baseline_y,
            run.pixel_size,
            run.color,
        )
    }

    fn measure(&self, text: &str, pixel_size: f32) -> Option<InkExtent> {
        ink_extent(self, text, pixel_size)
    }
}

pub(crate) fn style(theme: DesktopTheme, locale: Locale, raster_scale: usize) -> PanelStyle {
    PanelStyle {
        painter: Arc::new(PreviewTextPainter::default()),
        raster_scale,
        scheme: theme.scheme(),
        locale,
    }
}

pub(crate) fn snapshot(surface: RasterSurface) -> Result<ShmBufferSnapshot, String> {
    let (width, height) = (surface.width(), surface.height());
    ShmBufferSnapshot::from_rgba8(width, height, surface.into_pixels())
}

pub(crate) fn preview_semantic_rgb(theme: DesktopTheme, role: SemanticColorRole) -> [u8; 3] {
    aurea_panel_raster::semantic_rgb(theme.scheme(), role)
}

pub(crate) fn resolve_notification_material(
    theme: DesktopTheme,
    reduced_transparency: bool,
) -> ([u8; 4], [u8; 4]) {
    aurea_panel_raster::resolve_notification_material(theme.scheme(), reduced_transparency)
}

/// Floating Acrylic fill and border (the Quick Settings panel material);
/// same recipe as the compositor's `floating_panel_material`.
pub(crate) fn floating_panel_material(
    theme: DesktopTheme,
    reduced_transparency: bool,
) -> ([u8; 4], [u8; 4]) {
    let material = resolve_material(MaterialRole::FloatingAcrylic, theme.scheme())
        .expect("canonical floating Acrylic material must resolve");
    let fill = if reduced_transparency {
        material.opaque_fallback.or(material.fill)
    } else {
        material.fill
    }
    .expect("canonical floating Acrylic fill must resolve");
    let mut border = material.border.unwrap_or(fill);
    if reduced_transparency {
        border.alpha = 255;
    }
    (
        [fill.red, fill.green, fill.blue, fill.alpha],
        [border.red, border.green, border.blue, border.alpha],
    )
}
