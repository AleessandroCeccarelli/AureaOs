// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal dropdown menus
// Copyright (C) 2026 Alessandro Ceccarelli

//! What each menu group contains. Terminal commands run through the same
//! dispatcher as shortcuts and the palette; nothing here executes anything.

use aurea_terminal_runtime::{TerminalCommand, TerminalShortcutMap};

use super::shortcut_text::chord_text;
use crate::MenuGroup;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropdownAction {
    Command(TerminalCommand),
    OpenPalette,
    OpenPreferences,
    /// Scroll to the next (`true`) or previous prompt.
    JumpPrompt(bool),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DropdownEntry {
    Item {
        label: &'static str,
        action: DropdownAction,
        shortcut: Option<String>,
    },
    Separator,
}

const PALETTE_HINT: &str = "Ctrl+Shift+P";
const COPY_HINT: &str = "Ctrl+C";
const PREFERENCES_HINT: &str = "Ctrl+,";

/// Entries of `group`; shortcut hints come from the live shortcut map.
/// A menu item running `command`, with its live shortcut as the hint.
pub(super) fn command_entry(
    shortcuts: &TerminalShortcutMap,
    label: &'static str,
    command: TerminalCommand,
) -> DropdownEntry {
    DropdownEntry::Item {
        label,
        action: DropdownAction::Command(command),
        shortcut: match command {
            // Shown as in Windows; the menu action works with or without a
            // selection check, plain Ctrl+C itself is resolved by the view.
            TerminalCommand::Copy => Some(COPY_HINT.into()),
            _ => shortcuts
                .bindings()
                .iter()
                .find(|binding| binding.command == command)
                .map(|binding| chord_text(&binding.chord)),
        },
    }
}

pub fn entries_for(group: MenuGroup, shortcuts: &TerminalShortcutMap) -> Vec<DropdownEntry> {
    use TerminalCommand as C;
    let command = |label, command: C| command_entry(shortcuts, label, command);
    let separator = || DropdownEntry::Separator;
    match group {
        MenuGroup::File => vec![
            command("New tab", C::NewTab),
            command("Close tab", C::CloseTab),
            separator(),
            DropdownEntry::Item {
                label: "Preferences",
                action: DropdownAction::OpenPreferences,
                shortcut: Some(PREFERENCES_HINT.into()),
            },
        ],
        MenuGroup::Edit => vec![
            command("Copy", C::Copy),
            command("Paste", C::Paste),
            separator(),
            command("Find in output", C::Find),
        ],
        MenuGroup::View => vec![
            command("Increase font size", C::IncreaseFontSize),
            command("Decrease font size", C::DecreaseFontSize),
            command("Reset font size", C::ResetFontSize),
            separator(),
            DropdownEntry::Item {
                label: "Previous prompt",
                action: DropdownAction::JumpPrompt(false),
                shortcut: Some("Ctrl+Shift+Up".into()),
            },
            DropdownEntry::Item {
                label: "Next prompt",
                action: DropdownAction::JumpPrompt(true),
                shortcut: Some("Ctrl+Shift+Down".into()),
            },
            separator(),
            command("Clear scrollback", C::ClearScrollback),
            command("Toggle full screen", C::ToggleFullscreen),
        ],
        MenuGroup::Tabs => vec![
            command("Next tab", C::NextTab),
            command("Previous tab", C::PreviousTab),
        ],
        MenuGroup::Help => vec![DropdownEntry::Item {
            label: "Command palette",
            action: DropdownAction::OpenPalette,
            shortcut: Some(PALETTE_HINT.into()),
        }],
    }
}

#[cfg(test)]
#[path = "../../tests/unit/dropdown_items_tests.rs"]
mod tests;
