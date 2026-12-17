// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal window chrome
// Copyright (C) 2026 Alessandro Ceccarelli

//! Client-area chrome drawn by Terminal itself: the tab strip.
//!
//! The title bar and its three window controls stay compositor-owned. Files:
//! `tab_layout` (where each tab sits, pure geometry and hit testing) and
//! `tab_plan` (tab strip to a themed render plan).

mod tab_layout;
mod tab_plan;

pub use tab_layout::{TabHit, TabLayout, TabSlot, TabSpec};
pub use tab_plan::tab_strip_plan;

/// Rows of terminal cells occupied by the tab strip.
pub const TAB_STRIP_ROWS: u16 = 2;
