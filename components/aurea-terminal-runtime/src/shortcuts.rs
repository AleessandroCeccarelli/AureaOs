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
}

/// Stable menu grouping for frontend presentation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TerminalMenuGroup {
    File,
    Edit,
    View,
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
pub const TERMINAL_COMMANDS: [TerminalCommandDescriptor; 12] = [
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
        group: TerminalMenuGroup::File,
        label_key: "terminal.command.next_tab",
        description_key: "terminal.command.next_tab.description",
    },
    TerminalCommandDescriptor {
        command: TerminalCommand::PreviousTab,
        group: TerminalMenuGroup::File,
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
        let bindings = [
            (C::NewTab, Ch("t".into()), ctrl_shift(true)),
            (C::CloseTab, Ch("w".into()), ctrl_shift(true)),
            (C::Copy, Ch("c".into()), ctrl_shift(true)),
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
mod tests {
    use super::*;

    fn ctrl_shift() -> KeyModifiers {
        KeyModifiers {
            control: true,
            shift: true,
            ..KeyModifiers::default()
        }
    }

    #[test]
    fn default_shortcuts_cover_common_terminal_workflows() {
        let map = TerminalShortcutMap::default();
        assert_eq!(
            map.resolve(&KeyCode::Character("t".into()), ctrl_shift()),
            Some(TerminalCommand::NewTab)
        );
        assert_eq!(
            map.resolve(&KeyCode::Character("c".into()), ctrl_shift()),
            Some(TerminalCommand::Copy)
        );
        assert_eq!(
            map.resolve(&KeyCode::Character("v".into()), ctrl_shift()),
            Some(TerminalCommand::Paste)
        );
        assert_eq!(
            map.resolve(&KeyCode::Character("f".into()), ctrl_shift()),
            Some(TerminalCommand::Find)
        );
    }

    #[test]
    fn ordinary_control_c_remains_shell_interrupt_input() {
        let map = TerminalShortcutMap::default();
        assert_eq!(
            map.resolve(
                &KeyCode::Character("c".into()),
                KeyModifiers {
                    control: true,
                    ..KeyModifiers::default()
                },
            ),
            None
        );
    }

    #[test]
    fn super_shortcuts_are_never_claimed_by_terminal() {
        let map = TerminalShortcutMap::default();
        assert_eq!(
            map.resolve(
                &KeyCode::Character("t".into()),
                KeyModifiers {
                    control: true,
                    shift: true,
                    super_key: true,
                    alt: false
                },
            ),
            None
        );
        assert!(
            TerminalKeyChord::new(
                KeyCode::Character("a".into()),
                KeyModifiers {
                    super_key: true,
                    ..KeyModifiers::default()
                },
            )
            .is_none()
        );
    }

    #[test]
    fn conflicting_binding_is_rejected_without_changing_map() {
        let mut map = TerminalShortcutMap::default();
        let before = map.clone();
        let result = map.bind(
            TerminalCommand::Paste,
            TerminalKeyChord::new(KeyCode::Character("t".into()), ctrl_shift()).unwrap(),
        );
        assert_eq!(
            result.unwrap_err(),
            TerminalShortcutError::Conflict(TerminalShortcutConflict {
                requested: TerminalCommand::Paste,
                occupied_by: TerminalCommand::NewTab,
            }),
        );
        assert_eq!(map, before);
    }

    #[test]
    fn rebinding_replaces_old_shortcut_and_is_case_insensitive() {
        let mut map = TerminalShortcutMap::default();
        map.bind(
            TerminalCommand::Find,
            TerminalKeyChord::new(KeyCode::Character("g".into()), ctrl_shift()).unwrap(),
        )
        .unwrap();
        assert_eq!(
            map.resolve(&KeyCode::Character("G".into()), ctrl_shift()),
            Some(TerminalCommand::Find)
        );
        assert_eq!(
            map.resolve(&KeyCode::Character("f".into()), ctrl_shift()),
            None
        );
    }

    #[test]
    fn reserved_super_modifier_cannot_be_bound_even_via_direct_chord_construction() {
        let mut map = TerminalShortcutMap::default();
        let chord = TerminalKeyChord {
            key: KeyCode::Character("x".into()),
            modifiers: KeyModifiers {
                super_key: true,
                ..KeyModifiers::default()
            },
        };
        assert_eq!(
            map.bind(TerminalCommand::Find, chord),
            Err(TerminalShortcutError::ReservedSuperModifier),
        );
    }

    #[test]
    fn unbinding_is_idempotent() {
        let mut map = TerminalShortcutMap::default();
        assert!(map.unbind(TerminalCommand::Find));
        assert!(!map.unbind(TerminalCommand::Find));
    }
}
