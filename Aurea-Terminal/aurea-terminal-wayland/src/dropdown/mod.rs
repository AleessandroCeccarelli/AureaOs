// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal dropdown menus
// Copyright (C) 2026 Alessandro Ceccarelli

//! Dropdowns of the menu bar and the right-click menu. Files: `items`
//! (content per group), `context_items` (right-click content), `layout`
//! (geometry and hit testing), `shortcut_text` (hints) and `paint`.

mod context_items;
mod items;
mod layout;
mod paint;
mod shortcut_text;

pub use context_items::context_entries;
pub use items::{DropdownAction, DropdownEntry, entries_for, mark_checked};
pub use layout::DropdownLayout;
pub use paint::paint_dropdown;
pub use shortcut_text::chord_text;

use crate::MenuGroup;

/// Where an open dropdown comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropdownSource {
    /// Opened from a label of the menu row.
    Menu(MenuGroup),
    /// Opened by a right click; the top-left corner in logical pixels.
    Context { x: u32, y: u32 },
}

/// The dropdown currently open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DropdownState {
    pub source: DropdownSource,
    pub hovered: Option<usize>,
}
