// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Panel Preview
// Copyright (C) 2026 Alessandro Ceccarelli

//! Panel Preview adapter for the shared AureaOS text engine.
//!
//! Font inventory and immutable bytes come from aurea-font-services.
//! Shaping, fallback and glyph rasterization are owned by aurea-ui-paint.
//! This adapter only bridges the panel's RGBA8 target to UI Paint's BGRA8 canvas.

mod backend;
mod raster;

pub(crate) use backend::PreviewFontBackend;
pub(crate) use raster::draw;

#[cfg(test)]
#[path = "../../tests/unit/text_adapter_tests.rs"]
mod tests;
