// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal overlays
// Copyright (C) 2026 Alessandro Ceccarelli

//! Modal overlays floating above the terminal: command palette, find bar and
//! preferences panel.
//!
//! Files: `fuzzy` (matching), `catalog` (palette rows from the canonical command
//! catalog), `palette` and `find` (state), `paint` (drawing). Overlay input is
//! translated once into [`OverlayKey`]; the view owns what each key does.

mod catalog;
mod find;
mod fuzzy;
mod paint;
mod palette;
mod preferences;

pub use catalog::{PaletteEntry, palette_entries};
pub use find::FindState;
pub use fuzzy::fuzzy_score;
pub use paint::paint_overlay;
pub use palette::PaletteState;
pub use preferences::{PREFERENCE_ROWS, PreferenceRow, PreferencesState};

/// Which overlay, if any, is open.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Overlay {
    #[default]
    None,
    Palette(PaletteState),
    Find(FindState),
    Preferences(PreferencesState),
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
