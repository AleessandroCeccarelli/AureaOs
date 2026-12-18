// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal dropdown menus
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_terminal_runtime::{TerminalCommand, TerminalShortcutMap};

use super::context_entries;
use crate::dropdown::{DropdownAction, DropdownEntry};

fn commands(entries: &[DropdownEntry]) -> Vec<TerminalCommand> {
    entries
        .iter()
        .filter_map(|entry| match entry {
            DropdownEntry::Item {
                action: DropdownAction::Command(command),
                ..
            } => Some(*command),
            _ => None,
        })
        .collect()
}

#[test]
fn copy_is_offered_only_with_a_selection() {
    let map = TerminalShortcutMap::default();
    assert!(commands(&context_entries(true, &map)).contains(&TerminalCommand::Copy));
    assert!(!commands(&context_entries(false, &map)).contains(&TerminalCommand::Copy));
}

#[test]
fn paste_find_and_clear_are_always_offered() {
    let map = TerminalShortcutMap::default();
    let commands = commands(&context_entries(false, &map));
    for expected in [
        TerminalCommand::Paste,
        TerminalCommand::Find,
        TerminalCommand::ClearScrollback,
    ] {
        assert!(commands.contains(&expected), "{expected:?} missing");
    }
}
