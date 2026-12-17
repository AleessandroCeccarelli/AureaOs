// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal overlays
// Copyright (C) 2026 Alessandro Ceccarelli

//! Command palette entries derived from the canonical Terminal command catalog.

use aurea_terminal_runtime::{TERMINAL_COMMANDS, TerminalCommand, TerminalMenuGroup};

/// One row of the command palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaletteEntry {
    pub command: TerminalCommand,
    pub label: &'static str,
    pub group: &'static str,
}

fn label(command: TerminalCommand) -> &'static str {
    match command {
        TerminalCommand::NewTab => "New tab",
        TerminalCommand::CloseTab => "Close tab",
        TerminalCommand::NextTab => "Next tab",
        TerminalCommand::PreviousTab => "Previous tab",
        TerminalCommand::Copy => "Copy",
        TerminalCommand::Paste => "Paste",
        TerminalCommand::Find => "Find in output",
        TerminalCommand::ClearScrollback => "Clear scrollback",
        TerminalCommand::IncreaseFontSize => "Increase font size",
        TerminalCommand::DecreaseFontSize => "Decrease font size",
        TerminalCommand::ResetFontSize => "Reset font size",
        TerminalCommand::ToggleFullscreen => "Toggle full screen",
    }
}

fn group(group: TerminalMenuGroup) -> &'static str {
    match group {
        TerminalMenuGroup::File => "File",
        TerminalMenuGroup::Edit => "Edit",
        TerminalMenuGroup::View => "View",
        TerminalMenuGroup::Search => "Search",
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
