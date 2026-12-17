// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal window chrome
// Copyright (C) 2026 Alessandro Ceccarelli

//! Client-area chrome drawn by Terminal itself: menu row and tab row.
//!
//! The title bar and its three window controls stay compositor-owned. Files:
//! `menu_layout` / `tab_layout` (pure geometry and hit testing), `menu_plan` /
//! `tab_plan` (themed render rows), `chrome_plan` (both rows as one plan) and
//! `shapes` (accent underline and rounded corners painted on pixels) and
//! `icon_source` / `icon_raster` / `icon_paint` (Fluent symbols and the
//! Terminal icon, rasterized from SVG).

mod chrome_plan;
mod flatten;
mod icon_paint;
mod icon_raster;
mod icon_source;
mod menu_layout;
mod menu_plan;
mod shapes;
mod tab_layout;
mod tab_plan;

pub use chrome_plan::chrome_plan;
pub use flatten::flatten;
pub use icon_paint::paint_chrome_icons;
pub use icon_raster::IconCache;
pub use menu_layout::{MenuHit, MenuLayout};
pub use shapes::decorate_chrome;
pub use tab_layout::{TabHit, TabLayout, TabSlot, TabSpec};

/// Rows of the chrome plan: menu row, then tab row.
pub const CHROME_ROWS: u16 = 2;
/// Pixel height of each chrome row (44px menu / 48px tabs in the design doc).
pub const CHROME_ROW_PX: u32 = 46;
/// Total pixel height of the chrome above the terminal grid.
pub const CHROME_HEIGHT: u32 = CHROME_ROWS as u32 * CHROME_ROW_PX;
