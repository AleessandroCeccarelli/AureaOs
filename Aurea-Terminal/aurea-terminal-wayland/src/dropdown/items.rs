// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal dropdown menus
// Copyright (C) 2026 Alessandro Ceccarelli

//! What each menu group contains. Terminal commands run through the same
//! dispatcher as shortcuts and the palette; nothing here executes anything.

use crate::labels::text;
use aurea_human_interfaces::localization::TerminalText as T;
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
        /// Drawn with a check mark: the setting behind the item is on.
        checked: bool,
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
        checked: false,
    }
}

/// Mark the item that runs `command` as checked (or not).
pub fn mark_checked(entries: &mut [DropdownEntry], command: TerminalCommand, on: bool) {
    for entry in entries {
        if let DropdownEntry::Item {
            action: DropdownAction::Command(candidate),
            checked,
            ..
        } = entry
            && *candidate == command
        {
            *checked = on;
        }
    }
}

pub fn entries_for(group: MenuGroup, shortcuts: &TerminalShortcutMap) -> Vec<DropdownEntry> {
    use TerminalCommand as C;
    let command = |label, command: C| command_entry(shortcuts, label, command);
    let separator = || DropdownEntry::Separator;
    match group {
        MenuGroup::File => vec![
            command(text(T::NewTab), C::NewTab),
            command(text(T::NewWindow), C::NewWindow),
            command(text(T::DuplicateTab), C::DuplicateTab),
            separator(),
            command(text(T::CloseTab), C::CloseTab),
            separator(),
            DropdownEntry::Item {
                label: text(T::Preferences),
                action: DropdownAction::OpenPreferences,
                shortcut: Some(PREFERENCES_HINT.into()),
                checked: false,
            },
            separator(),
            command(text(T::QuitTerminal), C::Quit),
        ],
        MenuGroup::Edit => vec![
            command(text(T::Copy), C::Copy),
            command(text(T::Paste), C::Paste),
            command(text(T::SelectAll), C::SelectAll),
            separator(),
            command(text(T::FindInOutput), C::Find),
        ],
        MenuGroup::View => vec![
            command(text(T::IncreaseFontSize), C::IncreaseFontSize),
            command(text(T::DecreaseFontSize), C::DecreaseFontSize),
            command(text(T::ResetFontSize), C::ResetFontSize),
            separator(),
            DropdownEntry::Item {
                label: text(T::PreviousPrompt),
                action: DropdownAction::JumpPrompt(false),
                shortcut: Some("Ctrl+Shift+Up".into()),
                checked: false,
            },
            DropdownEntry::Item {
                label: text(T::NextPrompt),
                action: DropdownAction::JumpPrompt(true),
                shortcut: Some("Ctrl+Shift+Down".into()),
                checked: false,
            },
            command(text(T::ScrollToTop), C::ScrollToTop),
            command(text(T::ScrollToBottom), C::ScrollToBottom),
            separator(),
            command(text(T::ClearScrollback), C::ClearScrollback),
            command(text(T::ResetTerminal), C::ResetTerminal),
            command(text(T::ToggleReadOnly), C::ToggleReadOnly),
            command(text(T::CycleColorScheme), C::CycleColorScheme),
            separator(),
            command(text(T::ToggleFullscreen), C::ToggleFullscreen),
        ],
        MenuGroup::Tabs => vec![
            command(text(T::NextTab), C::NextTab),
            command(text(T::PreviousTab), C::PreviousTab),
            separator(),
            command(text(T::MoveTabLeft), C::MoveTabLeft),
            command(text(T::MoveTabRight), C::MoveTabRight),
            command(text(T::RenameTab), C::RenameTab),
            separator(),
            command(text(T::CloseOtherTabs), C::CloseOtherTabs),
            command(text(T::CloseTabsToRight), C::CloseTabsToRight),
        ],
        MenuGroup::Help => vec![
            DropdownEntry::Item {
                label: text(T::CommandPalette),
                action: DropdownAction::OpenPalette,
                shortcut: Some(PALETTE_HINT.into()),
                checked: false,
            },
            command(text(T::ShowShortcuts), C::ShowShortcuts),
            separator(),
            command(text(T::ShowAbout), C::ShowAbout),
        ],
    }
}

#[cfg(test)]
#[path = "../../tests/unit/dropdown_items_tests.rs"]
mod tests;
