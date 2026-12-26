use aurea_terminal_runtime::{TerminalCommand, TerminalShortcutMap};

use super::{DropdownAction, DropdownEntry, entries_for};
use crate::MenuGroup;

#[test]
fn every_group_has_content_and_commands_carry_shortcut_hints() {
    let map = TerminalShortcutMap::default();
    for group in MenuGroup::ORDERED {
        assert!(!entries_for(group, &map).is_empty(), "{group:?} is empty");
    }
    let file = entries_for(MenuGroup::File, &map);
    assert!(matches!(
        &file[0],
        DropdownEntry::Item { action: DropdownAction::Command(TerminalCommand::NewTab), shortcut: Some(hint), .. } if hint == "Ctrl+Shift+T"
    ));
}

#[test]
fn every_terminal_command_is_reachable_from_some_menu() {
    let map = TerminalShortcutMap::default();
    let reachable: Vec<TerminalCommand> = MenuGroup::ORDERED
        .iter()
        .flat_map(|group| entries_for(*group, &map))
        .filter_map(|entry| match entry {
            DropdownEntry::Item {
                action: DropdownAction::Command(command),
                ..
            } => Some(command),
            _ => None,
        })
        .collect();
    for descriptor in aurea_terminal_runtime::TERMINAL_COMMANDS {
        assert!(
            reachable.contains(&descriptor.command),
            "{:?} has no menu item",
            descriptor.command
        );
    }
}

#[test]
fn no_menu_starts_or_ends_with_a_separator_or_repeats_one() {
    let map = TerminalShortcutMap::default();
    for group in MenuGroup::ORDERED {
        let entries = entries_for(group, &map);
        assert!(!matches!(entries.first(), Some(DropdownEntry::Separator)));
        assert!(!matches!(entries.last(), Some(DropdownEntry::Separator)));
        for pair in entries.windows(2) {
            assert!(
                !(matches!(pair[0], DropdownEntry::Separator)
                    && matches!(pair[1], DropdownEntry::Separator)),
                "{group:?} has two separators in a row"
            );
        }
    }
}

#[test]
fn the_window_and_tab_commands_are_in_the_expected_menus() {
    let map = TerminalShortcutMap::default();
    let has = |group, wanted: TerminalCommand| {
        entries_for(group, &map).iter().any(|entry| {
            matches!(entry, DropdownEntry::Item { action: DropdownAction::Command(c), .. } if *c == wanted)
        })
    };
    assert!(has(MenuGroup::File, TerminalCommand::NewWindow));
    assert!(has(MenuGroup::File, TerminalCommand::Quit));
    assert!(has(MenuGroup::Edit, TerminalCommand::SelectAll));
    assert!(has(MenuGroup::View, TerminalCommand::ResetTerminal));
    assert!(has(MenuGroup::Tabs, TerminalCommand::CloseOtherTabs));
}

#[test]
fn mark_checked_marks_only_the_matching_command() {
    let map = TerminalShortcutMap::default();
    let mut entries = entries_for(MenuGroup::View, &map);
    assert!(
        entries
            .iter()
            .all(|entry| !matches!(entry, DropdownEntry::Item { checked: true, .. }))
    );
    super::mark_checked(&mut entries, TerminalCommand::ToggleReadOnly, true);
    let checked: Vec<_> = entries
        .iter()
        .filter_map(|entry| match entry {
            DropdownEntry::Item {
                action: DropdownAction::Command(command),
                checked: true,
                ..
            } => Some(*command),
            _ => None,
        })
        .collect();
    assert_eq!(checked, vec![TerminalCommand::ToggleReadOnly]);
    super::mark_checked(&mut entries, TerminalCommand::ToggleReadOnly, false);
    assert!(
        entries
            .iter()
            .all(|entry| !matches!(entry, DropdownEntry::Item { checked: true, .. }))
    );
}
