// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Panel Raster
// Copyright (C) 2026 Alessandro Ceccarelli

//! Shell presentation rasters: what the notification toasts, the OSD, the
//! notification center and the Quick Settings panel look like, as pixels.
//!
//! Ownership (see `docs/architecture/AUREAOS-FRAMEWORK-OWNERSHIP-MAP.md`):
//! presentation of notifications, OSD and shell panels belongs to the Shell
//! and Human Interfaces, not to the compositor. This crate therefore knows
//! nothing about Wayland, legacy compositor backend, GPUs or renderers. It consumes the layout
//! and state contracts of `aurea-desktop-api`, the design tokens of
//! `aurea-human-interfaces`, and produces owned premultiplied RGBA8
//! [`RasterSurface`]s that whichever presenter is active uploads and places.
//!
//! Glyph rasterization is deliberately *not* here: font ownership is the font
//! service's (`docs/architecture/AUREA-FONT-SERVICE-CONTRACT.md`). Builders
//! receive a [`TextPainter`]; today the compositor supplies its existing
//! rasterizer, later the shared font service can.
//!
//! Every builder draws in logical coordinates at an integer `raster_scale`,
//! so the same code is sharp from a 1366x768 laptop to a 4K panel.

mod canvas;
mod notification_center;
mod osd;
mod palette;
mod quick_settings;
mod surface;
mod text;
mod toasts;

pub use canvas::{Canvas, PanelStyle};
pub use notification_center::notification_center_content;
pub use osd::osd_plate;
pub use palette::{resolve_notification_material, semantic_rgb, semantic_rgba};
pub use quick_settings::quick_settings_surface;
pub use surface::{RasterSurface, RasterSurfaceError};
pub use text::{InkExtent, TextPainter, TextRun, ink_extent, truncate, wrap};
pub use toasts::{toast_card_content, toast_clear_all};

/// Raster density for toasts, the OSD and the notification center on an
/// output of the given device scale: at least 2x, so text never starts soft,
/// and the next whole number above fractional scales, so the GPU only ever
/// scales down.
pub fn output_raster_scale(output_scale: f64) -> usize {
    if !output_scale.is_finite() || output_scale <= 0.0 {
        return 2;
    }
    (output_scale.ceil() as usize).clamp(2, 4)
}

#[cfg(test)]
#[path = "../tests/unit/lib_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../tests/unit/builders_tests.rs"]
mod builders_tests;
