// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal font backend
// Copyright (C) 2026 Alessandro Ceccarelli

//! Terminal grid font adapter and shared proportional chrome text.
//!
//! Responsibilities are split by file: `discovery` classifies explicit
//! developer font sources, `family` chooses grid faces, `face` owns loaded
//! font bytes, `metrics` derives the cell grid, `shaping` talks to HarfRust,
//! `raster` talks to Swash, `cache` bounds grid glyph storage and `backend`
//! composes them behind the Aurea-owned [`crate::TextShaper`] contract.
//! Proportional chrome text is delegated to the shared UI Paint engine through
//! the modular `ui_font` adapter. No third-party type is exposed.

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
