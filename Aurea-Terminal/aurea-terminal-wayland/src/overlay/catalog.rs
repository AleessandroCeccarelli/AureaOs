// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal overlays
// Copyright (C) 2026 Alessandro Ceccarelli

//! Command palette entries derived from the canonical Terminal command catalog.

use crate::labels::text;
use aurea_human_interfaces::localization::TerminalText as T;
use aurea_terminal_runtime::{TERMINAL_COMMANDS, TerminalCommand, TerminalMenuGroup};

/// One row of the command palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaletteEntry {
    pub command: TerminalCommand,
    pub label: &'static str,
    pub group: &'static str,
}

pub(crate) fn command_label(command: TerminalCommand) -> &'static str {
    label(command)
}

fn label(command: TerminalCommand) -> &'static str {
    match command {
        TerminalCommand::NewTab => text(T::NewTab),
        TerminalCommand::CloseTab => text(T::CloseTab),
        TerminalCommand::NextTab => text(T::NextTab),
        TerminalCommand::PreviousTab => text(T::PreviousTab),
        TerminalCommand::Copy => text(T::Copy),
        TerminalCommand::Paste => text(T::Paste),
        TerminalCommand::Find => text(T::FindInOutput),
        TerminalCommand::ClearScrollback => text(T::ClearScrollback),
        TerminalCommand::IncreaseFontSize => text(T::IncreaseFontSize),
        TerminalCommand::DecreaseFontSize => text(T::DecreaseFontSize),
        TerminalCommand::ResetFontSize => text(T::ResetFontSize),
        TerminalCommand::ToggleFullscreen => text(T::ToggleFullscreen),
        TerminalCommand::NewWindow => text(T::NewWindow),
        TerminalCommand::DuplicateTab => text(T::DuplicateTab),
        TerminalCommand::Quit => text(T::QuitTerminal),
        TerminalCommand::SelectAll => text(T::SelectAll),
        TerminalCommand::ScrollToTop => text(T::ScrollToTop),
        TerminalCommand::ScrollToBottom => text(T::ScrollToBottom),
        TerminalCommand::ResetTerminal => text(T::ResetTerminal),
        TerminalCommand::ToggleReadOnly => text(T::ToggleReadOnly),
        TerminalCommand::CycleColorScheme => text(T::CycleColorScheme),
        TerminalCommand::MoveTabLeft => text(T::MoveTabLeft),
        TerminalCommand::MoveTabRight => text(T::MoveTabRight),
        TerminalCommand::CloseOtherTabs => text(T::CloseOtherTabs),
        TerminalCommand::CloseTabsToRight => text(T::CloseTabsToRight),
        TerminalCommand::RenameTab => text(T::RenameTab),
        TerminalCommand::ShowShortcuts => text(T::ShowShortcuts),
        TerminalCommand::ShowAbout => text(T::ShowAbout),
    }
}

fn group(group: TerminalMenuGroup) -> &'static str {
    match group {
        TerminalMenuGroup::File => text(T::MenuFile),
        TerminalMenuGroup::Edit => text(T::MenuEdit),
        TerminalMenuGroup::View => text(T::MenuView),
        TerminalMenuGroup::Tabs => text(T::MenuTabs),
        TerminalMenuGroup::Help => text(T::MenuHelp),
        TerminalMenuGroup::Search => text(T::MenuSearch),
    }
}

/// Every Terminal command, in catalog order.
pub fn palette_entries() -> Vec<PaletteEntry> {
    TERMINAL_COMMANDS
        .iter()
        .map(|descriptor| PaletteEntry {
            command: descriptor.command,
            label: label(descriptor.command),
            group: group(descriptor.group),
        })
        .collect()
}

#[cfg(test)]
#[path = "../../tests/unit/overlay_catalog_tests.rs"]
mod tests;
