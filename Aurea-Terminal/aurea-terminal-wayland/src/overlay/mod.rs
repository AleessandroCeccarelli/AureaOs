// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal overlays
// Copyright (C) 2026 Alessandro Ceccarelli

//! Modal overlays floating above the terminal: command palette, find bar,
//! preferences panel, rename prompt, shortcut reference and about card.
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
mod rename;
mod shortcuts;

pub use catalog::{PaletteEntry, palette_entries};
pub use find::FindState;
pub use fuzzy::fuzzy_score;
pub use paint::paint_overlay;
pub use palette::PaletteState;
pub use preferences::{PREFERENCE_ROWS, PreferenceRow, PreferencesState};
pub use rename::{MAX_TAB_NAME_CHARS, RenameState};
pub use shortcuts::{SHORTCUT_ROWS_SHOWN, ShortcutRow, ShortcutsState, shortcut_rows};

/// Which overlay, if any, is open.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Overlay {
    #[default]
    None,
    Palette(PaletteState),
    Find(FindState),
    Preferences(PreferencesState),
    Rename(RenameState),
    Shortcuts(ShortcutsState),
    About,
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
    /// Find bar: match case, whole word, regular expression.
    ToggleCase,
    ToggleWholeWord,
    ToggleRegex,
}
