// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal dropdown menus
// Copyright (C) 2026 Alessandro Ceccarelli

//! Menu bar dropdowns. Files: `items` (content per group), `layout`
//! (geometry and hit testing), `shortcut_text` (hints) and `paint`.

mod items;
mod layout;
mod paint;
mod shortcut_text;

pub use items::{DropdownAction, DropdownEntry, entries_for};
pub use layout::DropdownLayout;
pub use paint::paint_dropdown;
pub use shortcut_text::chord_text;

use crate::MenuGroup;

/// The dropdown currently open under the menu row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DropdownState {
    pub group: MenuGroup,
    pub hovered: Option<usize>,
}
