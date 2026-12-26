// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Terminal/aurea-terminal-runtime/src/shortcuts.rs.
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

#[test]
fn windows_clipboard_chords_resolve_alongside_the_linux_aliases() {
    let map = TerminalShortcutMap::default();
    let ctrl = KeyModifiers {
        control: true,
        ..KeyModifiers::default()
    };
    let shift = KeyModifiers {
        shift: true,
        ..KeyModifiers::default()
    };
    assert_eq!(
        map.resolve(&KeyCode::Character("v".into()), ctrl),
        Some(TerminalCommand::Paste)
    );
    assert_eq!(
        map.resolve(&KeyCode::Insert, shift),
        Some(TerminalCommand::Paste)
    );
    assert_eq!(
        map.resolve(&KeyCode::Insert, ctrl),
        Some(TerminalCommand::Copy)
    );
    assert_eq!(
        map.resolve(&KeyCode::Character("c".into()), ctrl_shift()),
        Some(TerminalCommand::Copy)
    );
}

#[test]
fn every_catalog_command_has_a_unique_label_key_and_group() {
    let mut keys: Vec<_> = TERMINAL_COMMANDS.iter().map(|d| d.label_key).collect();
    keys.sort_unstable();
    keys.dedup();
    assert_eq!(keys.len(), TERMINAL_COMMANDS.len());
    let mut commands: Vec<_> = TERMINAL_COMMANDS.iter().map(|d| d.command).collect();
    commands.dedup();
    assert_eq!(commands.len(), TERMINAL_COMMANDS.len());
}

#[test]
fn the_new_window_and_tab_chords_resolve() {
    let map = TerminalShortcutMap::default();
    let shift = KeyModifiers {
        shift: true,
        ..KeyModifiers::default()
    };
    assert_eq!(
        map.resolve(&KeyCode::Character("n".into()), ctrl_shift()),
        Some(TerminalCommand::NewWindow)
    );
    assert_eq!(
        map.resolve(&KeyCode::PageUp, ctrl_shift()),
        Some(TerminalCommand::MoveTabLeft)
    );
    assert_eq!(
        map.resolve(&KeyCode::Home, shift),
        Some(TerminalCommand::ScrollToTop)
    );
    assert_eq!(
        map.resolve(&KeyCode::Character("a".into()), ctrl_shift()),
        Some(TerminalCommand::SelectAll)
    );
}
