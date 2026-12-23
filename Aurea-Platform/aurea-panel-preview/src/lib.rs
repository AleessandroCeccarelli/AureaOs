// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Panel Preview
// Copyright (C) 2026 Alessandro Ceccarelli

//! Renders AureaOS shell panels to PNG with the compositor's own raster code.
//!
//! The text rasterizer and the toast/OSD content builders are loaded from the
//! compositor sources (see `build.rs` and `snapshots.rs`); nothing is copied
//! into the repository. Panel material, wallpaper and Fluent glyph placement
//! are recomposed here, so the output is a faithful *preview*, not a capture
//! of the GPU presenter.

mod buffer;
pub mod compose;
mod panels;
pub mod scenes;
mod snapshots;
mod theme;

include!(concat!(env!("OUT_DIR"), "/text_module.rs"));

pub use theme::DesktopTheme;
