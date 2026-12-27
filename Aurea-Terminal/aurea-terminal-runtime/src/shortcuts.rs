// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Runtime
// Copyright (C) 2026 Alessandro Ceccarelli

//! Semantic terminal commands and configurable keyboard shortcut resolution.
//!
//! The frontend owns menu rendering and dispatch. This module provides one
//! canonical command vocabulary and keeps desktop-reserved Super shortcuts out
//! of the terminal command map.

use aurea_terminal_core::{KeyCode, KeyModifiers};

/// A command exposed by Aurea Terminal's menus and command palette.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TerminalCommand {
    NewTab,
    CloseTab,
    NextTab,
    PreviousTab,
    Copy,
    Paste,
    Find,
    ClearScrollback,
    IncreaseFontSize,
    DecreaseFontSize,
    ResetFontSize,
    ToggleFullscreen,
    NewWindow,
    DuplicateTab,
    Quit,
    SelectAll,
    ScrollToTop,
    ScrollToBottom,
    ResetTerminal,
    ToggleReadOnly,
    MoveTabLeft,
    MoveTabRight,
    CloseOtherTabs,
    CloseTabsToRight,
    RenameTab,
    ShowShortcuts,
    ShowAbout,
    CycleColorScheme,
}

/// Stable menu grouping for frontend presentation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TerminalMenuGroup {
    File,
    Edit,
    View,
    Tabs,
    Help,
    Search,
}

/// Static metadata shared by menu and command-palette frontends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerminalCommandDescriptor {
    pub command: TerminalCommand,
    pub group: TerminalMenuGroup,
    pub label_key: &'static str,
    pub description_key: &'static str,
}

/// Canonical command catalog. Labels are localization keys, not hard-coded UI.
pub const TERMINAL_COMMANDS: [TerminalCommandDescriptor; 28] = [
    TerminalCommandDescriptor {
        command: TerminalCommand::NewTab,
        group: TerminalMenuGroup::File,
        label_key: "terminal.command.new_tab",
        description_key: "terminal.command.new_tab.description",
    },
    TerminalCommandDescriptor {
        command: TerminalCommand::CloseTab,
        group: TerminalMenuGroup::File,
        label_key: "terminal.command.close_tab",
        description_key: "terminal.command.close_tab.description",
    },
    TerminalCommandDescriptor {
        command: TerminalCommand::NextTab,
        group: TerminalMenuGroup::Tabs,
        label_key: "terminal.command.next_tab",
        description_key: "terminal.command.next_tab.description",
    },
    TerminalCommandDescriptor {
        command: TerminalCommand::PreviousTab,
        group: TerminalMenuGroup::Tabs,
        label_key: "terminal.command.previous_tab",
        description_key: "terminal.command.previous_tab.description",
    },
    TerminalCommandDescriptor {
        command: TerminalCommand::Copy,
        group: TerminalMenuGroup::Edit,
        label_key: "terminal.command.copy",
        description_key: "terminal.command.copy.description",
    },
    TerminalCommandDescriptor {
        command: TerminalCommand::Paste,
        group: TerminalMenuGroup::Edit,
        label_key: "terminal.command.paste",
        description_key: "terminal.command.paste.description",
    },
    TerminalCommandDescriptor {
        command: TerminalCommand::Find,
        group: TerminalMenuGroup::Search,
        label_key: "terminal.command.find",
        description_key: "terminal.command.find.description",
    },
    TerminalCommandDescriptor {
        command: TerminalCommand::ClearScrollback,
        group: TerminalMenuGroup::View,
        label_key: "terminal.command.clear_scrollback",
        description_key: "terminal.command.clear_scrollback.description",
    },
    TerminalCommandDescriptor {
        command: TerminalCommand::IncreaseFontSize,
        group: TerminalMenuGroup::View,
        label_key: "terminal.command.increase_font_size",
        description_key: "terminal.command.increase_font_size.description",
    },
    TerminalCommandDescriptor {
        command: TerminalCommand::DecreaseFontSize,
        group: TerminalMenuGroup::View,
        label_key: "terminal.command.decrease_font_size",
        description_key: "terminal.command.decrease_font_size.description",
    },
    TerminalCommandDescriptor {
        command: TerminalCommand::ResetFontSize,
        group: TerminalMenuGroup::View,
        label_key: "terminal.command.reset_font_size",
        description_key: "terminal.command.reset_font_size.description",
    },
    TerminalCommandDescriptor {
        command: TerminalCommand::ToggleFullscreen,
        group: TerminalMenuGroup::View,
        label_key: "terminal.command.toggle_fullscreen",
        description_key: "terminal.command.toggle_fullscreen.description",
    },
    TerminalCommandDescriptor {
        command: TerminalCommand::NewWindow,
        group: TerminalMenuGroup::File,
        label_key: "terminal.command.new_window",
        description_key: "terminal.command.new_window.description",
    },
    TerminalCommandDescriptor {
        command: TerminalCommand::DuplicateTab,
        group: TerminalMenuGroup::File,
        label_key: "terminal.command.duplicate_tab",
        description_key: "terminal.command.duplicate_tab.description",
    },
    TerminalCommandDescriptor {
        command: TerminalCommand::Quit,
        group: TerminalMenuGroup::File,
        label_key: "terminal.command.quit",
        description_key: "terminal.command.quit.description",
    },
    TerminalCommandDescriptor {
        command: TerminalCommand::SelectAll,
        group: TerminalMenuGroup::Edit,
        label_key: "terminal.command.select_all",
        description_key: "terminal.command.select_all.description",
    },
    TerminalCommandDescriptor {
        command: TerminalCommand::ScrollToTop,
        group: TerminalMenuGroup::View,
        label_key: "terminal.command.scroll_to_top",
        description_key: "terminal.command.scroll_to_top.description",
    },
    TerminalCommandDescriptor {
        command: TerminalCommand::ScrollToBottom,
        group: TerminalMenuGroup::View,
        label_key: "terminal.command.scroll_to_bottom",
        description_key: "terminal.command.scroll_to_bottom.description",
    },
    TerminalCommandDescriptor {
        command: TerminalCommand::ResetTerminal,
        group: TerminalMenuGroup::View,
        label_key: "terminal.command.reset_terminal",
        description_key: "terminal.command.reset_terminal.description",
    },
    TerminalCommandDescriptor {
        command: TerminalCommand::ToggleReadOnly,
        group: TerminalMenuGroup::View,
        label_key: "terminal.command.toggle_read_only",
        description_key: "terminal.command.toggle_read_only.description",
    },
    TerminalCommandDescriptor {
        command: TerminalCommand::CycleColorScheme,
        group: TerminalMenuGroup::View,
        label_key: "terminal.command.cycle_color_scheme",
        description_key: "terminal.command.cycle_color_scheme.description",
    },
    TerminalCommandDescriptor {
        command: TerminalCommand::MoveTabLeft,
        group: TerminalMenuGroup::Tabs,
        label_key: "terminal.command.move_tab_left",
        description_key: "terminal.command.move_tab_left.description",
    },
    TerminalCommandDescriptor {
        command: TerminalCommand::MoveTabRight,
        group: TerminalMenuGroup::Tabs,
        label_key: "terminal.command.move_tab_right",
        description_key: "terminal.command.move_tab_right.description",
    },
    TerminalCommandDescriptor {
        command: TerminalCommand::CloseOtherTabs,
        group: TerminalMenuGroup::Tabs,
        label_key: "terminal.command.close_other_tabs",
        description_key: "terminal.command.close_other_tabs.description",
    },
    TerminalCommandDescriptor {
        command: TerminalCommand::CloseTabsToRight,
        group: TerminalMenuGroup::Tabs,
        label_key: "terminal.command.close_tabs_to_right",
        description_key: "terminal.command.close_tabs_to_right.description",
    },
    TerminalCommandDescriptor {
        command: TerminalCommand::RenameTab,
        group: TerminalMenuGroup::Tabs,
        label_key: "terminal.command.rename_tab",
        description_key: "terminal.command.rename_tab.description",
    },
    TerminalCommandDescriptor {
        command: TerminalCommand::ShowShortcuts,
        group: TerminalMenuGroup::Help,
        label_key: "terminal.command.show_shortcuts",
        description_key: "terminal.command.show_shortcuts.description",
    },
    TerminalCommandDescriptor {
        command: TerminalCommand::ShowAbout,
        group: TerminalMenuGroup::Help,
        label_key: "terminal.command.show_about",
        description_key: "terminal.command.show_about.description",
    },
];

/// A logical key chord. Super is deliberately unsupported because it belongs
/// to the compositor's global shortcut namespace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalKeyChord {
    pub key: KeyCode,
    pub modifiers: KeyModifiers,
}

impl TerminalKeyChord {
    pub fn new(key: KeyCode, modifiers: KeyModifiers) -> Option<Self> {
        if modifiers.super_key {
            return None;
        }
        Some(Self { key, modifiers })
    }
}

/// One configurable command binding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalShortcutBinding {
    pub command: TerminalCommand,
    pub chord: TerminalKeyChord,
}

/// Shortcut map with safe defaults and deterministic conflict handling.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TerminalShortcutMap {
    bindings: Vec<TerminalShortcutBinding>,
}

impl Default for TerminalShortcutMap {
    fn default() -> Self {
        use KeyCode::Character as Ch;
        use TerminalCommand as C;
        let ctrl_shift = |shift| KeyModifiers {
            control: true,
            shift,
            ..KeyModifiers::default()
        };
        let ctrl = || KeyModifiers {
            control: true,
            ..KeyModifiers::default()
        };
        let shift_only = || KeyModifiers {
            shift: true,
            ..KeyModifiers::default()
        };
        let bindings = [
            (C::NewTab, Ch("t".into()), ctrl_shift(true)),
            (C::CloseTab, Ch("w".into()), ctrl_shift(true)),
            // Windows continuity: Ctrl+Insert / Shift+Insert / Ctrl+V, with the
            // Linux terminal chords kept as aliases. Plain Ctrl+C copies only
            // while text is selected and is handled by the frontend.
            (C::Copy, KeyCode::Insert, ctrl()),
            (C::Copy, Ch("c".into()), ctrl_shift(true)),
            (C::Paste, Ch("v".into()), ctrl()),
            (C::Paste, KeyCode::Insert, shift_only()),
            (C::Paste, Ch("v".into()), ctrl_shift(true)),
            (C::Find, Ch("f".into()), ctrl_shift(true)),
            (C::ClearScrollback, Ch("k".into()), ctrl_shift(true)),
            (C::NextTab, KeyCode::Tab, ctrl()),
            (C::PreviousTab, KeyCode::Tab, ctrl_shift(true)),
            (C::IncreaseFontSize, Ch("+".into()), ctrl()),
            (C::DecreaseFontSize, Ch("-".into()), ctrl()),
            (C::ResetFontSize, Ch("0".into()), ctrl()),
            (
                C::ToggleFullscreen,
                KeyCode::Function(11),
                KeyModifiers::default(),
            ),
            (C::NewWindow, Ch("n".into()), ctrl_shift(true)),
            (C::Quit, Ch("q".into()), ctrl_shift(true)),
            (C::SelectAll, Ch("a".into()), ctrl_shift(true)),
            (C::ScrollToTop, KeyCode::Home, shift_only()),
            (C::ScrollToBottom, KeyCode::End, shift_only()),
            (C::MoveTabLeft, KeyCode::PageUp, ctrl_shift(true)),
            (C::MoveTabRight, KeyCode::PageDown, ctrl_shift(true)),
        ]
        .into_iter()
        .map(|(command, key, modifiers)| TerminalShortcutBinding {
            command,
            chord: TerminalKeyChord { key, modifiers },
        })
        .collect();
        Self { bindings }
    }
}

impl TerminalShortcutMap {
    pub fn bindings(&self) -> &[TerminalShortcutBinding] {
        &self.bindings
    }

    /// Resolve a chord to a command. Character matching is ASCII
    /// case-insensitive; modifier matching is exact to avoid stealing input.
    pub fn resolve(&self, key: &KeyCode, modifiers: KeyModifiers) -> Option<TerminalCommand> {
        if modifiers.super_key {
            return None;
        }
        self.bindings
            .iter()
            .find(|binding| {
                binding.chord.modifiers == modifiers && keys_match(&binding.chord.key, key)
            })
            .map(|binding| binding.command)
    }

    /// Bind or replace a command shortcut. A chord already assigned to a
    /// different command is rejected, preserving the previous map unchanged.
    pub fn bind(
        &mut self,
        command: TerminalCommand,
        chord: TerminalKeyChord,
    ) -> Result<(), TerminalShortcutError> {
        if chord.modifiers.super_key {
            return Err(TerminalShortcutError::ReservedSuperModifier);
        }
        if let Some(existing) = self.bindings.iter().find(|binding| {
            binding.command != command
                && binding.chord.modifiers == chord.modifiers
                && keys_match(&binding.chord.key, &chord.key)
        }) {
            return Err(TerminalShortcutError::Conflict(TerminalShortcutConflict {
                requested: command,
                occupied_by: existing.command,
            }));
        }
        self.bindings.retain(|binding| binding.command != command);
        self.bindings
            .push(TerminalShortcutBinding { command, chord });
        Ok(())
    }

    pub fn unbind(&mut self, command: TerminalCommand) -> bool {
        let previous = self.bindings.len();
        self.bindings.retain(|binding| binding.command != command);
        previous != self.bindings.len()
    }
}

fn keys_match(left: &KeyCode, right: &KeyCode) -> bool {
    match (left, right) {
        (KeyCode::Character(a), KeyCode::Character(b)) => a.eq_ignore_ascii_case(b),
        (KeyCode::Function(a), KeyCode::Function(b)) => a == b,
        _ => left == right,
    }
}

/// Why a shortcut binding was rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalShortcutError {
    ReservedSuperModifier,
    Conflict(TerminalShortcutConflict),
}

/// A shortcut conflict that leaves the previous map untouched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerminalShortcutConflict {
    pub requested: TerminalCommand,
    pub occupied_by: TerminalCommand,
}

#[cfg(test)]
#[path = "../tests/unit/shortcuts_tests.rs"]
mod tests;
