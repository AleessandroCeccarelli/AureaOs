// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal window chrome
// Copyright (C) 2026 Alessandro Ceccarelli

//! Client-area chrome drawn by Terminal itself: menu row and tab row.
//!
//! The title bar and its three window controls stay compositor-owned. Every
//! file has one job: `menu_layout` / `tab_layout` (pixel geometry and hit
//! testing), `canvas` (pixel primitives), `card` (floating surface), `flatten` (translucent tokens to
//! opaque), `icon_source` / `icon_raster` / `icon_paint` (Fluent symbols and
//! the Terminal icon from SVG) and `chrome_paint` (draws the whole chrome).

mod canvas;
mod card;
mod chrome_paint;
mod flatten;
mod icon_paint;
mod icon_raster;
mod icon_source;
mod menu_layout;
mod tab_layout;

pub use canvas::Canvas;
pub use card::{CARD_RADIUS, paint_card};
pub use chrome_paint::paint_chrome;
pub use flatten::flatten;
pub use icon_paint::draw_icon;
pub use icon_raster::IconCache;
pub use icon_source::ChromeIcon;
pub use menu_layout::{MenuHit, MenuLayout};
pub use tab_layout::{TabHit, TabLayout, TabSlot, TabSpec};

/// Pixel height of each chrome row (44px menu / 48px tabs in the design doc).
pub const CHROME_ROW_PX: u32 = 46;
/// Total pixel height of the menu row and the tab row above the terminal grid.
pub const CHROME_HEIGHT: u32 = 2 * CHROME_ROW_PX;
/// Font size of menu and tab text.
pub const CHROME_FONT_PX: f32 = 15.0;
