// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal window chrome
// Copyright (C) 2026 Alessandro Ceccarelli

//! Client-area chrome drawn by Terminal itself: menu row and tab row.
//!
//! When the compositor offers no window decoration, Terminal also draws the
//! three window controls, the rounded corners and the resize border itself
//! (`caption`, `caption_paint`, `corners`, `resize_edge`, `frame_state`);
//! with server-side decoration it draws none of them. Every file has one job:
//! `menu_layout` / `tab_layout` (pixel geometry and hit
//! testing), `canvas` (pixel primitives), `card` (floating surface), `flatten` (translucent tokens to
//! opaque), `icon_source` / `icon_raster` / `icon_paint` (Fluent symbols and
//! the Terminal icon from SVG) and `chrome_paint` (draws the whole chrome).

mod badge;
mod canvas;
mod caption;
mod caption_paint;
mod card;
mod chrome_paint;
mod corners;
mod flatten;
mod frame_state;
mod icon_paint;
mod icon_raster;
mod icon_source;
mod menu_layout;
mod resize_edge;
mod tab_layout;

pub use badge::paint_badge;
pub use canvas::Canvas;
pub use caption::{CAPTION_BUTTON_WIDTH, CaptionButton, CaptionLayout};
pub use caption_paint::{CaptionInteraction, paint_caption};
pub use card::{CARD_RADIUS, paint_card};
pub use chrome_paint::paint_chrome;
pub use corners::round_corners;
pub use flatten::flatten;
pub use frame_state::{CORNER_RADIUS, FrameState, RESIZE_BORDER};
pub use icon_paint::draw_icon;
pub use icon_raster::IconCache;
pub use icon_source::ChromeIcon;
pub use menu_layout::{MenuHit, MenuLayout};
pub use resize_edge::{ResizeEdge, edge_at};
pub use tab_layout::{TabHit, TabLayout, TabSlot, TabSpec};

/// Pixel height of each chrome row (44px menu / 48px tabs in the design doc).
pub const CHROME_ROW_PX: u32 = 46;
/// Total pixel height of the menu row and the tab row above the terminal grid.
pub const CHROME_HEIGHT: u32 = 2 * CHROME_ROW_PX;
/// Font size of menu and tab text.
pub const CHROME_FONT_PX: f32 = 15.0;
