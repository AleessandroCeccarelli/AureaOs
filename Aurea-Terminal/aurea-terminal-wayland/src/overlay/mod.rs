// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal overlays
// Copyright (C) 2026 Alessandro Ceccarelli

//! Modal overlays floating above the terminal: command palette and find bar.
//!
//! Files: `fuzzy` (matching), `catalog` (palette rows from the canonical command
//! catalog), `palette` and `find` (state), `paint` (drawing). Overlay input is
//! translated once into [`OverlayKey`]; the view owns what each key does.

mod catalog;
mod find;
mod fuzzy;
mod paint;
mod palette;

pub use catalog::{PaletteEntry, palette_entries};
pub use find::FindState;
pub use fuzzy::fuzzy_score;
pub use paint::paint_overlay;
pub use palette::PaletteState;

/// Which overlay, if any, is open.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Overlay {
    #[default]
    None,
    Palette(PaletteState),
    Find(FindState),
}

/// Keys an overlay understands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OverlayKey {
    Text(String),
    Backspace,
    Up,
    Down,
    Enter,
    ShiftEnter,
    Escape,
}
