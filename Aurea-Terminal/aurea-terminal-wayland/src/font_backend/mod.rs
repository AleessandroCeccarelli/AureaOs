// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal font backend
// Copyright (C) 2026 Alessandro Ceccarelli

//! Private font adapter for the terminal renderer.
//!
//! Responsibilities are split by file: `discovery` classifies installed
//! fonts, `family` chooses faces, `face` owns font bytes, `metrics` derives the
//! cell grid, `shaping` talks to HarfRust, `raster` talks to Swash, `cache`
//! bounds glyph storage and `ui_font` (proportional system font for window chrome text) and `backend` (the manager) composes them behind the
//! Aurea-owned [`crate::TextShaper`] contract. No third-party type is exposed.

mod backend;
mod cache;
mod coverage;
mod discovery;
mod error;
mod face;
mod family;
mod metrics;
mod raster;
mod shaping;
mod ui_font;

pub use backend::{FontBackend, FontBackendConfig};
pub use error::FontBackendError;
pub use metrics::{CellMetrics, MAX_FONT_SIZE_PX, MIN_FONT_SIZE_PX};
pub use ui_font::UiFont;

#[cfg(test)]
#[path = "../../tests/unit/font_backend_tests.rs"]
mod tests;
