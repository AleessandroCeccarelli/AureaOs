// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Panel Preview
// Copyright (C) 2026 Alessandro Ceccarelli

//! Standalone text adapter used by the panel preview tool.
//!
//! Font inventory and immutable font bytes come from aurea-font-services.
//! Shaping and pixel rasterization remain private to this preview adapter.

mod backend;
mod raster;
mod shaping;

pub(crate) use backend::PreviewFontBackend;
pub(crate) use raster::draw;
pub(crate) use shaping::ShapedGlyph;

#[cfg(test)]
#[path = "../../tests/unit/text_adapter_tests.rs"]
mod tests;
