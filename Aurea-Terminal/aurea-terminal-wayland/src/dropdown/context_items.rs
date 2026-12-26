// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal dropdown menus
// Copyright (C) 2026 Alessandro Ceccarelli

//! Content of the right-click menu over the terminal output.

use crate::labels::text;
use aurea_human_interfaces::localization::TerminalText as T;
use aurea_terminal_runtime::{TerminalCommand, TerminalShortcutMap};

use super::items::{DropdownEntry, command_entry};

/// Copy is offered only while there is a selection to copy.
pub fn context_entries(has_selection: bool, shortcuts: &TerminalShortcutMap) -> Vec<DropdownEntry> {
    use TerminalCommand as C;
    let mut entries = Vec::new();
    if has_selection {
        entries.push(command_entry(shortcuts, text(T::Copy), C::Copy));
    }
    entries.push(command_entry(shortcuts, text(T::Paste), C::Paste));
    entries.push(command_entry(shortcuts, text(T::SelectAll), C::SelectAll));
    entries.push(DropdownEntry::Separator);
    entries.push(command_entry(shortcuts, text(T::FindInOutput), C::Find));
    entries.push(command_entry(
        shortcuts,
        text(T::ClearScrollback),
        C::ClearScrollback,
    ));
    entries
}

#[cfg(test)]
#[path = "../../tests/unit/dropdown_context_items_tests.rs"]
mod tests;
