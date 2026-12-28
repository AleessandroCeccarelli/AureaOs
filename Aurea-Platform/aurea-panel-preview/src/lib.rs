// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Panel Preview
// Copyright (C) 2026 Alessandro Ceccarelli

//! Renders AureaOS shell panels to PNG with the shared panel raster builders.
//!
//! Font inventory comes from `aurea-font-services`; this developer tool owns a
//! small shaping/rasterization adapter and does not depend on compositor sources.
//! Panel material, wallpaper and Fluent glyph placement are recomposed here, so
//! the output is a faithful *preview*, not a capture of the GPU presenter.

mod buffer;
pub mod compose;
pub mod scenes;
mod snapshots;
mod theme;
mod text;

pub use theme::DesktopTheme;

#[cfg(test)]
#[path = "../tests/unit/text_adapter_tests.rs"]
mod text_adapter_tests;
