// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — UI Paint
// Copyright (C) 2026 Alessandro Ceccarelli

//! Modular text engine: manager, shaping, metrics, glyph cache and rasterizer.

mod cache;
mod glyph;
mod manager;
mod metrics;
mod raster;
mod run;
mod shaping;

pub use manager::TextFace;
pub use run::TextRunManager;
