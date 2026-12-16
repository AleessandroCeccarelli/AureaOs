// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal input adapters
// Copyright (C) 2026 Alessandro Ceccarelli

//! Pure translation of Wayland input into terminal concepts.
//!
//! No Wayland object appears here, so every rule is unit-testable. One file
//! per responsibility: `keymap` (keys), `hit` (pixels to cells), `clicks`
//! (multi-click counting), `wheel` (scroll accumulation).

mod clicks;
mod hit;
mod keymap;
mod wheel;

pub use clicks::{ClickCount, ClickTracker};
pub use hit::{GridPoint, cell_at};
pub use keymap::{KeyInput, translate_key};
pub use wheel::WheelAccumulator;
